//! Panel AI Chat. Memakai slot sidebar yang sama dengan Explorer (layout tidak berubah).
use crate::ai::{self, Message, Provider, Role};
use crate::config;
use eframe::egui::{self, Key, Modifiers, RichText};
use patra_settings::PatraSettings;
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Default)]
pub struct Chat {
    messages: Vec<Message>,
    input: String,
    token: String,
    remember: bool,
    attach: bool,
    loaded: Option<Provider>,
    pending: Option<Receiver<Result<String, String>>>,
}

/// File aktif yang boleh dilampirkan.
pub struct OpenFile<'a> { pub name: String, pub path: Option<&'a Path>, pub text: &'a str }

impl Chat {
    /// Ambil jawaban yang sudah tiba; dipanggil tiap frame walau panel tertutup.
    pub fn poll(&mut self) {
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Permintaan terhenti".into()),
        };
        self.pending = None;
        let (role, text) = match result { Ok(t) => (Role::Assistant, t), Err(e) => (Role::Error, e) };
        self.messages.push(Message { role, sent: text.clone(), text });
    }

    fn send(&mut self, ctx: &egui::Context, provider: Provider, model: &str, file: Option<OpenFile>) {
        let question = self.input.trim().to_string();
        if question.is_empty() || self.token.trim().is_empty() || self.pending.is_some() { return; }
        let (mut shown, mut sent) = (question.clone(), question.clone());
        if self.attach && let Some(f) = file {
            if f.path.is_some_and(patra_security::is_secret_path) {
                shown.push_str("\n(file rahasia tidak dilampirkan)");
            } else {
                let body: String = f.text.chars().take(ai::MAX_CONTEXT_CHARS).collect();
                sent = format!("{question}\n\nFile `{}`:\n```\n{body}\n```", f.name);
                shown.push_str(&format!("\n+ {}", f.name));
                if body.len() < f.text.len() { shown.push_str(" (dipotong)"); }
            }
        }
        self.messages.push(Message { role: Role::User, text: shown, sent });
        match ai::build(provider, model, self.token.trim(), &self.messages) {
            Ok(request) => {
                let wake = ctx.clone();
                self.pending = Some(ai::send(provider, request, move || wake.request_repaint()));
                self.input.clear();
            }
            Err(e) => self.messages.push(Message { role: Role::Error, sent: e.clone(), text: e }),
        }
    }

    /// Mengembalikan pesan untuk status bar bila penyimpanan gagal.
    pub fn show(&mut self, ui: &mut egui::Ui, settings: &mut PatraSettings, file: Option<OpenFile>) -> Option<String> {
        let mut error = None;
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.strong("AI Chat");
            changed |= ui.checkbox(&mut settings.ai_agent_enabled, "Aktif").changed();
        });
        if !settings.ai_agent_enabled {
            ui.label("Centang \"Aktif\", lalu masukkan token Gemini atau OpenAI. Selama non-aktif tidak ada data yang dikirim.");
            if changed { error = config::save(settings).err().map(|e| format!("Gagal menyimpan pengaturan: {e}")); }
            return error;
        }

        let mut provider = Provider::from_id(&settings.ai_provider);
        ui.horizontal(|ui| {
            changed |= ui.radio_value(&mut provider, Provider::Gemini, "Gemini").changed();
            changed |= ui.radio_value(&mut provider, Provider::OpenAi, "OpenAI").changed();
        });
        settings.ai_provider = provider.id().into();
        if self.loaded != Some(provider) {
            // Ganti penyedia: token milik penyedia lain tidak boleh ikut terkirim.
            let saved = config::load_token(provider.id());
            self.remember = saved.is_some();
            self.token = saved.unwrap_or_default();
            self.loaded = Some(provider);
        }
        let model = match provider { Provider::Gemini => &mut settings.gemini_model, Provider::OpenAi => &mut settings.openai_model };
        ui.horizontal(|ui| {
            ui.label("Model");
            changed |= ui.add(egui::TextEdit::singleline(model).desired_width(f32::INFINITY)).lost_focus();
        });
        let model = model.clone();
        let token = ui.add(egui::TextEdit::singleline(&mut self.token).password(true).hint_text("Token API").desired_width(f32::INFINITY));
        let toggled = ui.checkbox(&mut self.remember, "Simpan token di komputer ini").changed();
        if toggled || (token.lost_focus() && self.remember) {
            let value = self.remember.then(|| self.token.trim());
            if let Err(e) = config::store_token(provider.id(), value) { error = Some(format!("Gagal menyimpan token: {e}")); }
        }
        if changed && let Err(e) = config::save(settings) { error = Some(format!("Gagal menyimpan pengaturan: {e}")); }
        ui.separator();

        let mut send = false;
        egui::TopBottomPanel::bottom("ai_input").frame(egui::Frame::none()).show_inside(ui, |ui| {
            let id = egui::Id::new("ai_pertanyaan");
            // Enter mengirim; Shift+Enter membuat baris baru.
            if ui.memory(|m| m.has_focus(id)) && !ui.input(|i| i.modifiers.shift) {
                send |= ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            }
            ui.add_space(6.0);
            ui.add(egui::TextEdit::multiline(&mut self.input).id(id).hint_text("Tanya AI...").desired_rows(3).desired_width(f32::INFINITY));
            ui.checkbox(&mut self.attach, "Sertakan file aktif");
            ui.horizontal(|ui| {
                let ready = self.pending.is_none() && !self.token.trim().is_empty();
                send |= ui.add_enabled(ready, egui::Button::new("Kirim")).clicked();
                if ui.button("Hapus obrolan").clicked() { self.messages.clear(); self.pending = None; }
                if self.pending.is_some() { ui.spinner(); }
            });
        });
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            for (n, m) in self.messages.iter().enumerate() {
                ui.push_id(n, |ui| {
                    let who = match m.role { Role::User => "Anda", Role::Assistant => "AI", Role::Error => "Galat" };
                    ui.horizontal(|ui| {
                        ui.strong(who);
                        if m.role == Role::Assistant && ui.small_button("Salin").clicked() { ui.output_mut(|o| o.copied_text = m.text.clone()); }
                    });
                    let text = RichText::new(&m.text);
                    let text = if m.role == Role::Error { text.color(ui.visuals().error_fg_color) } else { text };
                    ui.add(egui::Label::new(text).wrap().selectable(true));
                });
                ui.add_space(6.0);
            }
        });
        if send { self.send(ui.ctx(), provider, &model, file); }
        error
    }
}
