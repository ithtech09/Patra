//! Panel mode AI Agent: menjembatani crate `patra-ai-agent` dengan UI.
//! Agent berjalan di thread sendiri; UI hanya menampilkan dan memberi persetujuan.
use crate::ai;
use crate::config;
use crate::markdown::{self, CodeStyle};
use eframe::egui::{self, Key, Modifiers, RichText};
use patra_ai_agent::{Event, Host, Preview, Provider, Request, Response, Sandbox, Session};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Weak};
use std::time::Duration;

enum Msg {
    Event(Event),
    Approve(Preview, SyncSender<Result<(), String>>),
    Done(Result<(), String>, Box<Session>),
}

struct AppHost { tx: Sender<Msg>, alive: Weak<()>, agent: ureq::Agent, wake: egui::Context }

impl AppHost {
    fn tell(&self, message: Msg) -> bool {
        let sent = self.tx.send(message).is_ok();
        self.wake.request_repaint();
        sent
    }
}

impl Host for AppHost {
    fn post(&mut self, request: &Request) -> Result<Response, String> {
        let mut response = self.agent.post(&request.url).header(request.header.0, &request.header.1).send_json(&request.body)
            .map_err(|e| format!("Gagal terhubung: {e}"))?;
        let status = response.status().as_u16();
        Ok(Response { status, body: response.body_mut().read_json().unwrap_or_default() })
    }
    fn wait(&mut self, seconds: u64) -> bool {
        for _ in 0..seconds * 10 {
            if self.alive.strong_count() == 0 { break; }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.alive.strong_count() > 0
    }
    fn approve(&mut self, preview: Preview) -> Result<(), String> {
        let (reply, answer) = sync_channel(1);
        if !self.tell(Msg::Approve(preview, reply)) { return Err("dibatalkan".into()); }
        answer.recv().unwrap_or_else(|_| Err("dibatalkan".into()))
    }
    fn event(&mut self, event: Event) { self.tell(Msg::Event(event)); }
}

#[derive(PartialEq)]
enum Line { Task, Reply, Step, Error }

#[derive(Default)]
pub struct AgentPanel {
    lines: Vec<(Line, String)>,
    input: String,
    running: Option<(Receiver<Msg>, Arc<()>)>,
    session: Option<Box<Session>>,
    root: Option<PathBuf>,
    pending: Option<(Preview, SyncSender<Result<(), String>>)>,
    /// Buat dan ubah langsung dijalankan. Hapus selalu bertanya.
    auto_approve: bool,
    changed: bool,
}

const UNSAVED: &str = "file sedang diedit di editor dan belum disimpan";

impl AgentPanel {
    pub fn waiting(&self) -> bool { self.pending.is_some() }

    /// `true` sekali setiap ada file yang diubah agent.
    pub fn take_changed(&mut self) -> bool { std::mem::take(&mut self.changed) }

    fn stop(&mut self, note: &str) {
        if self.running.take().is_some() && !note.is_empty() { self.lines.push((Line::Step, note.into())); }
        self.pending = None;
    }

    /// Dipanggil tiap frame. `unsaved` memeriksa apakah path punya perubahan belum tersimpan.
    pub fn poll(&mut self, root: Option<&Path>, unsaved: &dyn Fn(&Path) -> bool) {
        if self.root.as_deref() != root {
            // Ganti folder: hentikan tugas dan lupakan konteks proyek lama.
            self.stop("Folder proyek diganti; tugas dihentikan.");
            self.session = None;
            self.root = root.map(Path::to_path_buf);
        }
        loop {
            let Some((rx, _)) = &self.running else { return };
            let Ok(message) = rx.try_recv() else { return };
            match message {
                Msg::Event(Event::Text(t)) => self.lines.push((Line::Reply, t)),
                Msg::Event(Event::Step(s)) => self.lines.push((Line::Step, s)),
                Msg::Event(Event::Changed(_)) => self.changed = true,
                Msg::Approve(preview, reply) => {
                    if unsaved(&preview.target) { let _ = reply.send(Err(UNSAVED.into())); }
                    else if self.auto_approve && !preview.destructive { let _ = reply.send(Ok(())); }
                    else { self.pending = Some((preview, reply)); }
                }
                Msg::Done(result, session) => {
                    if let Err(e) = result { self.lines.push((Line::Error, e)); }
                    self.session = Some(session);
                    self.running = None;
                    self.pending = None;
                }
            }
        }
    }

    fn start(&mut self, ctx: &egui::Context, provider: Provider, model: &str, token: &str) {
        let task = self.input.trim().to_string();
        let Some(root) = self.root.clone() else { return };
        if task.is_empty() || token.is_empty() || self.running.is_some() { return; }
        let session = match self.session.take().filter(|s| s.matches(provider, model)) {
            Some(s) => Ok(s),
            None => Session::new(provider, model).map(Box::new),
        };
        let prepared = session.and_then(|s| Sandbox::new(&root, &config::dir().join("agent-backup")).map(|b| (s, b)));
        let (mut session, sandbox) = match prepared {
            Ok(ready) => ready,
            Err(e) => { self.lines.push((Line::Error, e)); return; }
        };
        self.lines.push((Line::Task, task.clone()));
        self.input.clear();
        let (tx, rx) = channel();
        let alive = Arc::new(());
        let mut host = AppHost { tx, alive: Arc::downgrade(&alive), agent: ai::http_agent(), wake: ctx.clone() };
        let token = token.to_string();
        std::thread::spawn(move || {
            let result = patra_ai_agent::run(&mut session, &sandbox, &token, &task, &mut host);
            host.tell(Msg::Done(result, session));
        });
        self.running = Some((rx, alive));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, provider: ai::Provider, model: &str, token: &str, style: &CodeStyle) {
        let Some(root) = self.root.clone() else {
            ui.label("Buka folder proyek dulu (File > Buka Folder). Agent hanya bekerja di dalam folder itu.");
            return;
        };
        let provider = match provider { ai::Provider::Gemini => Provider::Gemini, ai::Provider::OpenAi => Provider::OpenAi };
        let name = root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned());
        ui.label(RichText::new(format!("Hanya di folder: {name}")).strong()).on_hover_text(root.display().to_string());
        ui.label(RichText::new("Tanpa terminal. Jalankan proyek secara manual.").small());

        let mut send = false;
        egui::TopBottomPanel::bottom("agent_input").frame(egui::Frame::none()).show_inside(ui, |ui| {
            let id = egui::Id::new("agent_tugas");
            if ui.memory(|m| m.has_focus(id)) && !ui.input(|i| i.modifiers.shift) {
                send |= ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            }
            ui.add_space(6.0);
            if let Some((preview, _)) = &self.pending {
                let mut answer = None;
                ui.group(|ui| {
                    ui.label(RichText::new(&preview.title).strong());
                    if !preview.detail.is_empty() {
                        egui::ScrollArea::vertical().id_salt("agent_preview").max_height(160.0).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(&preview.detail).monospace().small()).wrap().selectable(true));
                        });
                    }
                    ui.horizontal(|ui| {
                        let yes = if preview.destructive { "Setujui hapus" } else { "Setujui" };
                        if ui.button(yes).clicked() { answer = Some(Ok(())); }
                        if ui.button("Tolak").clicked() { answer = Some(Err("ditolak pengguna".to_string())); }
                    });
                });
                if let Some(answer) = answer && let Some((_, reply)) = self.pending.take() { let _ = reply.send(answer); }
            }
            ui.add(egui::TextEdit::multiline(&mut self.input).id(id).hint_text("Tugas untuk agent...").desired_rows(3).desired_width(f32::INFINITY));
            ui.checkbox(&mut self.auto_approve, "Setujui otomatis buat/ubah").on_hover_text("Menghapus tetap selalu bertanya.");
            ui.horizontal(|ui| {
                if self.running.is_some() {
                    if ui.button("Hentikan").clicked() { self.stop("Dihentikan."); }
                    ui.spinner();
                } else {
                    send |= ui.add_enabled(!token.is_empty(), egui::Button::new("Jalankan")).clicked();
                    if ui.button("Hapus riwayat").clicked() { self.lines.clear(); self.session = None; }
                }
            });
        });
        egui::ScrollArea::vertical().id_salt("agent_log").auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            for (n, (line, text)) in self.lines.iter().enumerate() {
                ui.push_id(n, |ui| match line {
                    Line::Task => {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                            egui::Frame::group(ui.style()).rounding(10.0).show(ui, |ui| ui.add(egui::Label::new(text).wrap()));
                        });
                    }
                    Line::Reply => markdown::show(ui, text, style),
                    Line::Step => { ui.add(egui::Label::new(RichText::new(format!("• {text}")).small()).wrap()); }
                    Line::Error => { ui.add(egui::Label::new(RichText::new(text).color(ui.visuals().error_fg_color)).wrap().selectable(true)); }
                });
                ui.add_space(4.0);
            }
        });
        if send { self.start(ui.ctx(), provider, model, token.trim()); }
    }
}
