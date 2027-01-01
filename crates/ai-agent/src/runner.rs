//! Loop agent: tanya model, jalankan alat yang diminta, kirim hasilnya, ulangi.
use crate::protocol::{Request, Session};
use crate::sandbox::Sandbox;
use crate::tools::{Action, Preview};
use serde_json::{json, Value};
use std::path::PathBuf;

/// Batas agar agent tidak berputar tanpa henti.
pub const MAX_STEPS: usize = 25;
const MAX_CALLS: usize = 60;
const BACKOFF: [u64; 2] = [2, 5];

pub struct Response { pub status: u16, pub body: Value }

pub enum Event { Text(String), Step(String), Changed(PathBuf) }

/// Disediakan aplikasi: jaringan, pembatalan, persetujuan, dan tampilan.
pub trait Host {
    fn post(&mut self, request: &Request) -> Result<Response, String>;
    /// Tunggu sekian detik; `false` berarti pengguna membatalkan.
    fn wait(&mut self, seconds: u64) -> bool;
    /// Dipanggil untuk setiap perubahan. `Err(alasan)` menolaknya.
    fn approve(&mut self, preview: Preview) -> Result<(), String>;
    fn event(&mut self, event: Event);
}

fn ask(session: &mut Session, token: &str, host: &mut dyn Host) -> Result<crate::Turn, String> {
    let request = session.request(token);
    let mut attempt = 0;
    loop {
        if !host.wait(0) { return Err("Dibatalkan".into()); }
        let response = host.post(&request)?;
        if (200..300).contains(&response.status) { return session.absorb(&response.body); }
        let detail = response.body["error"]["message"].as_str().unwrap_or("tanpa keterangan");
        let busy = matches!(response.status, 429 | 500 | 502 | 503 | 504 | 529);
        if !busy || attempt >= BACKOFF.len() {
            let hint = if busy { " Coba lagi nanti atau pilih model lain." } else { "" };
            return Err(format!("API menolak (HTTP {}): {detail}{hint}", response.status));
        }
        host.event(Event::Step(format!("Server penuh, mencoba lagi ({}/{})...", attempt + 1, BACKOFF.len())));
        if !host.wait(BACKOFF[attempt]) { return Err("Dibatalkan".into()); }
        attempt += 1;
    }
}

fn perform(call_name: &str, args: &Value, sandbox: &Sandbox, host: &mut dyn Host) -> Result<Value, String> {
    let action = Action::parse(call_name, args)?;
    let preview = action.preview(sandbox)?;
    if action.mutates() {
        let target = preview.target.clone();
        host.approve(preview)?;
        if !host.wait(0) { return Err("Dibatalkan".into()); }
        let result = action.execute(sandbox)?;
        host.event(Event::Step(action.label()));
        host.event(Event::Changed(target));
        Ok(result)
    } else {
        host.event(Event::Step(action.label()));
        action.execute(sandbox)
    }
}

/// Jalankan satu tugas. Bila gagal, riwayat dikembalikan seperti sebelum tugas.
pub fn run(session: &mut Session, sandbox: &Sandbox, token: &str, task: &str, host: &mut dyn Host) -> Result<(), String> {
    let before = session.len();
    session.push_user(task);
    let result = drive(session, sandbox, token, host);
    if result.is_err() { session.truncate(before.min(session.len())); }
    result
}

fn drive(session: &mut Session, sandbox: &Sandbox, token: &str, host: &mut dyn Host) -> Result<(), String> {
    let mut used = 0;
    for _ in 0..MAX_STEPS {
        let turn = ask(session, token, host)?;
        if !turn.text.trim().is_empty() { host.event(Event::Text(turn.text)); }
        if turn.calls.is_empty() { return Ok(()); }
        let results = turn.calls.into_iter().map(|call| {
            used += 1;
            let outcome = if used > MAX_CALLS { Err("batas jumlah operasi tercapai".into()) } else { perform(&call.name, &call.args, sandbox, host) };
            let result = outcome.unwrap_or_else(|error| {
                host.event(Event::Step(format!("Ditolak {}: {error}", call.name)));
                json!({"error": error})
            });
            (call, result)
        }).collect();
        session.push_results(results);
    }
    Err(format!("Agent berhenti setelah {MAX_STEPS} langkah; kirim tugas lanjutan bila belum selesai"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::Provider;
    use std::path::Path;

    fn project(name: &str) -> (PathBuf, PathBuf, Sandbox) {
        let base = std::env::temp_dir().join(format!("patra-agent-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("proyek");
        std::fs::create_dir_all(root.join("src")).expect("folder");
        std::fs::create_dir_all(root.join(".git")).expect("git");
        std::fs::write(root.join("src/a.txt"), "lama").expect("a");
        std::fs::write(root.join(".env"), "RAHASIA=1").expect("env");
        std::fs::write(base.join("luar.txt"), "luar").expect("luar");
        let sandbox = Sandbox::new(&root, &base.join("cadangan")).expect("sandbox");
        (base, root, sandbox)
    }
    fn action(name: &str, path: &str) -> Action { Action::parse(name, &json!({"path": path, "content": "baru"})).expect("aksi") }

    #[test]
    fn tidak_bisa_keluar_atau_menyentuh_rahasia() {
        let (base, _root, sandbox) = project("batas");
        for path in ["../luar.txt", "src/../../luar.txt", "/etc/passwd", "C:\\Windows\\x", "\\\\server\\x", "a.txt:stream", ".env", ".ENV", ".env.", ".env ", ".git/config", "kunci.pem", "CON", "nul.txt", "a/..\\..\\x"] {
            for tool in ["read_file", "create_file", "update_file", "delete", "create_folder"] {
                assert!(action(tool, path).execute(&sandbox).is_err(), "{tool} {path}");
            }
        }
        for path in ["", ".", "./"] { assert!(action("delete", path).execute(&sandbox).is_err(), "akar {path:?}"); }
        assert_eq!(std::fs::read_to_string(base.join("luar.txt")).expect("luar"), "luar");
        let listed = action("list_dir", "").execute(&sandbox).expect("daftar").to_string();
        assert!(listed.contains("src/a.txt") && !listed.contains(".env") && !listed.contains(".git"), "{listed}");
        let _ = std::fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_ditolak() {
        let (base, root, sandbox) = project("link");
        std::os::unix::fs::symlink(&base, root.join("keluar")).expect("link");
        for tool in ["read_file", "update_file", "delete"] {
            assert!(action(tool, "keluar/luar.txt").execute(&sandbox).is_err(), "{tool}");
        }
        assert!(action("create_file", "keluar/baru.txt").execute(&sandbox).is_err());
        assert!(action("delete", "keluar").execute(&sandbox).is_err());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn ubah_dan_hapus_membuat_cadangan() {
        let (base, root, sandbox) = project("cadang");
        let saved = action("update_file", "src/a.txt").execute(&sandbox).expect("ubah");
        assert_eq!(std::fs::read_to_string(root.join("src/a.txt")).expect("baca"), "baru");
        assert_eq!(std::fs::read_to_string(saved["backup"].as_str().expect("path")).expect("cadangan"), "lama");
        let saved = action("delete", "src").execute(&sandbox).expect("hapus");
        assert!(!root.join("src").exists());
        assert!(Path::new(saved["backup"].as_str().expect("path")).join("a.txt").is_file());
        std::fs::create_dir_all(root.join("conf")).expect("conf");
        std::fs::write(root.join("conf/.env"), "x").expect("env");
        assert!(action("delete", "conf").execute(&sandbox).is_err());
        let _ = std::fs::remove_dir_all(base);
    }

    struct Fake { replies: Vec<(u16, Value)>, sent: Vec<Value>, allow: bool, steps: Vec<String> }
    impl Host for Fake {
        fn post(&mut self, request: &Request) -> Result<Response, String> {
            self.sent.push(request.body.clone());
            let (status, body) = self.replies.remove(0);
            Ok(Response { status, body })
        }
        fn wait(&mut self, _: u64) -> bool { true }
        fn approve(&mut self, _: Preview) -> Result<(), String> { if self.allow { Ok(()) } else { Err("ditolak pengguna".into()) } }
        fn event(&mut self, event: Event) { if let Event::Step(s) = event { self.steps.push(s); } }
    }

    #[test]
    fn loop_gemini_menjaga_tanda_pikiran_dan_menghormati_penolakan() {
        let (base, root, sandbox) = project("loop");
        let call = json!({"candidates":[{"content":{"role":"model","parts":[{"functionCall":{"id":"1","name":"create_file","args":{"path":"b.txt","content":"isi"}},"thoughtSignature":"TANDA"}]}}]});
        let done = json!({"candidates":[{"content":{"role":"model","parts":[{"text":"selesai"}]}}]});
        for allow in [false, true] {
            let mut host = Fake { replies: vec![(503, json!({})), (200, call.clone()), (200, done.clone())], sent: vec![], allow, steps: vec![] };
            let mut session = Session::new(Provider::Gemini, "gemini-3.8-flash").expect("sesi");
            run(&mut session, &sandbox, "k", "buat b.txt", &mut host).expect("jalan");
            assert_eq!(root.join("b.txt").exists(), allow);
            let last = host.sent.last().expect("kirim");
            assert_eq!(last["contents"][1]["parts"][0]["thoughtSignature"], "TANDA");
            assert_eq!(last["contents"][2]["parts"][0]["functionResponse"]["id"], "1");
        }
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn loop_openai_dan_riwayat_dipulihkan_saat_gagal() {
        let (base, _root, sandbox) = project("openai");
        let call = json!({"status":"completed","output":[{"type":"reasoning","encrypted_content":"X"},{"type":"function_call","call_id":"c1","name":"read_file","arguments":"{\"path\":\"src/a.txt\"}"}]});
        let mut host = Fake { replies: vec![(200, call), (400, json!({"error":{"message":"salah"}}))], sent: vec![], allow: true, steps: vec![] };
        let mut session = Session::new(Provider::OpenAi, "gpt-6-luna").expect("sesi");
        assert!(run(&mut session, &sandbox, "k", "baca", &mut host).is_err());
        assert_eq!(host.sent[1]["input"][3]["type"], "function_call_output");
        assert!(host.sent[1]["input"][3]["output"].as_str().is_some_and(|o| o.contains("lama")));
        assert_eq!(session.len(), 0);
        let _ = std::fs::remove_dir_all(base);
    }
}
