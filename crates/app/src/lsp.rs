//! Klien LSP minimal. I/O berjalan di thread terpisah agar UI tidak terblokir.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};

fn servers(lang: &str) -> &'static [&'static str] {
    match lang {
        "c" | "cpp" => &["clangd"], "python" => &["pyright-langserver --stdio", "pylsp"], "rust" => &["rust-analyzer"],
        "go" => &["gopls"], "js" | "ts" | "tsx" => &["typescript-language-server --stdio"], "php" => &["intelephense --stdio"],
        "html" => &["vscode-html-language-server --stdio"], "css" => &["vscode-css-language-server --stdio"],
        "json" => &["vscode-json-language-server --stdio"], "sql" => &["sqls"], "java" => &["jdtls"], _ => &[],
    }
}

pub fn uri(path: &Path) -> String {
    let p = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if p.starts_with('/') { "file://" } else { "file:///" });
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"/:._-~".contains(&b) { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); }
    }
    out
}

pub struct Item { pub text: String, pub sort: String }

pub struct Lsp {
    child: Child,
    tx: Sender<Value>,
    rx: Receiver<Value>,
    open: HashMap<String, (i64, String)>,
    pub ready: bool,
    pub latest: i64,
    next: i64,
}

impl Drop for Lsp { fn drop(&mut self) { let _ = self.child.kill(); } }

impl Lsp {
    pub fn start(lang: &str, root: &Path, wake: impl Fn() + Send + 'static) -> Option<Self> {
        let mut child = servers(lang).iter().find_map(|line| {
            let mut parts = line.split(' ');
            let name = parts.next()?;
            let args: Vec<&str> = parts.collect();
            // Instalasi npm di Windows berupa file .cmd.
            [name.to_string(), format!("{name}.cmd")].iter().find_map(|exe| {
                let mut c = Command::new(exe);
                c.args(&args).current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
                #[cfg(windows)]
                std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
                c.spawn().ok()
            })
        })?;
        let (mut stdin, stdout) = (child.stdin.take()?, child.stdout.take()?);
        let (tx, out_rx) = channel::<Value>();
        let (in_tx, rx) = channel::<Value>();
        std::thread::spawn(move || for msg in out_rx {
            let body = msg.to_string();
            if write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).and_then(|()| stdin.flush()).is_err() { break; }
        });
        std::thread::spawn(move || {
            let mut r = BufReader::new(stdout);
            loop {
                let mut len = 0usize;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 { return; }
                    if line.trim().is_empty() { break; }
                    if let Some(v) = line.strip_prefix("Content-Length:") { len = v.trim().parse().unwrap_or(0); }
                }
                let mut buf = vec![0; len.min(32 << 20)];
                if r.read_exact(&mut buf).is_err() { return; }
                if let Ok(v) = serde_json::from_slice(&buf) { if in_tx.send(v).is_err() { return; } wake(); }
            }
        });
        let lsp = Self { child, tx, rx, open: HashMap::new(), ready: false, latest: 0, next: 1 };
        lsp.send(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":std::process::id(),"rootUri":uri(root),
            "capabilities":{"textDocument":{"completion":{"completionItem":{"snippetSupport":false}}}}}}));
        Some(lsp)
    }
    fn send(&self, v: Value) { let _ = self.tx.send(v); }

    pub fn complete(&mut self, uri: &str, lang: &str, text: &str, line: usize, utf16_col: usize) {
        if !self.ready { return; }
        let id = match lang { "js" => "javascript", "ts" => "typescript", "tsx" => "typescriptreact", other => other };
        match self.open.get_mut(uri) {
            None => {
                self.send(json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":id,"version":1,"text":text}}}));
                self.open.insert(uri.into(), (1, text.into()));
            }
            Some((version, old)) if old != text => {
                *version += 1;
                *old = text.into();
                let v = *version;
                self.send(json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":v},"contentChanges":[{"text":text}]}}));
            }
            Some(_) => {}
        }
        self.next += 1;
        self.latest = self.next;
        self.send(json!({"jsonrpc":"2.0","id":self.latest,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":line,"character":utf16_col}}}));
    }

    pub fn poll(&mut self) -> Option<Vec<Item>> {
        let mut out = None;
        while let Ok(msg) = self.rx.try_recv() {
            if let Some(method) = msg["method"].as_str() {
                // Permintaan dari server harus dijawab agar server tidak menunggu.
                if !msg["id"].is_null() {
                    let result = if method == "workspace/configuration" { json!(vec![Value::Null; msg["params"]["items"].as_array().map_or(0, Vec::len)]) } else { Value::Null };
                    self.send(json!({"jsonrpc":"2.0","id":msg["id"],"result":result}));
                }
            } else if msg["id"] == 1 {
                self.ready = true;
                self.send(json!({"jsonrpc":"2.0","method":"initialized","params":{}}));
            } else if msg["id"] == self.latest {
                let r = &msg["result"];
                let list = r.as_array().or_else(|| r["items"].as_array());
                out = Some(list.into_iter().flatten().filter_map(|i| {
                    let label = i["label"].as_str()?.trim();
                    let mut text = i["textEdit"]["newText"].as_str().or_else(|| i["insertText"].as_str()).unwrap_or(label).to_string();
                    if matches!(i["kind"].as_i64(), Some(2 | 3)) && !text.contains('(') { text.push_str("()"); }
                    Some(Item { text, sort: i["sortText"].as_str().unwrap_or(label).to_string() })
                }).collect());
            }
        }
        out
    }
}
