//! Panel AI Chat. Memakai slot sidebar yang sama dengan Explorer (layout tidak berubah).
use crate::agent_ui::AgentPanel;
use crate::ai::{self, Message, Provider, Role};
use crate::config;
use crate::markdown::{self, CodeStyle};
use eframe::egui::{self, Key, Modifiers, RichText};
use patra_settings::PatraSettings;
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

#[derive(Default)]
pub struct Chat {
    messages: Vec<Message>,
    input: String,
    token: String,
    remember: bool,
    attach: bool,
    loaded: Option<Provider>,
    pending: Option<Receiver<ai::Event>>,
    /// Dibuang untuk membatalkan percobaan ulang yang sedang berjalan.
    alive: Option<Arc<()>>,
    status: String,
    pub agent: AgentPanel,
}

/// File aktif yang boleh dilampirkan.
pub struct OpenFile<'a> { pub name: String, pub path: Option<&'a Path>, pub text: &'a str }

impl Chat {
    /// Ambil jawaban yang sudah tiba; dipanggil tiap frame walau panel tertutup.
    pub fn poll(&mut self) {
        let result = loop {
            let Some(rx) = &self.pending else { return };
            match rx.try_recv() {
                Ok(ai::Event::Progress(status)) => self.status = status,
                Ok(ai::Event::Done(result)) => break result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => break Err("Permintaan terhenti".into()),
            }
        };
        self.pending = None;
        self.status.clear();
        self.messages.push(match result {
            // Keterangan model cadangan hanya ditampilkan, tidak ikut dikirim sebagai riwayat.
            Ok(reply) => Message {
                role: Role::Assistant,
                text: reply.note.map_or_else(|| reply.text.clone(), |n| format!("{n}\n\n{}", reply.text)),
                sent: reply.text,
            },
            Err(e) => Message { role: Role::Error, sent: e.clone(), text: e },
        });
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
        if self.request(ctx, provider, model) { self.input.clear(); }
    }

    /// Kirim riwayat saat ini ke model pilihan beserta cadangannya.
    fn request(&mut self, ctx: &egui::Context, provider: Provider, model: &str) -> bool {
        let built: Result<Vec<_>, String> = ai::candidates(provider, model).into_iter()
            .map(|m| ai::build(provider, &m, self.token.trim(), &self.messages).map(|r| (m, r))).collect();
        match built {
            Ok(requests) => {
                let alive = Arc::new(());
                let wake = ctx.clone();
                self.pending = Some(ai::send(provider, requests, Arc::downgrade(&alive), move || wake.request_repaint()));
                self.alive = Some(alive);
                true
            }
            Err(e) => { self.messages.push(Message { role: Role::Error, sent: e.clone(), text: e }); false }
        }
    }

    /// Mengembalikan pesan untuk status bar bila penyimpanan gagal.
    pub fn show(&mut self, ui: &mut egui::Ui, settings: &mut PatraSettings, file: Option<OpenFile>, style: &CodeStyle) -> Option<String> {
        let mut error = None;
        let mut changed = false;
        outline_controls(ui);
        ui.horizontal(|ui| {
            ui.strong("AI");
            changed |= ui.checkbox(&mut settings.ai_agent_enabled, "Aktif").changed();
        });
        if !settings.ai_agent_enabled {
            ui.label("Centang \"Aktif\", lalu masukkan token Gemini atau OpenAI. Selama non-aktif tidak ada data yang dikirim.");
            if changed { error = config::save(settings).err().map(|e| format!("Gagal menyimpan pengaturan: {e}")); }
            return error;
        }

        ui.horizontal(|ui| {
            changed |= ui.selectable_value(&mut settings.ai_agent_mode, false, "AI Chat").changed();
            changed |= ui.selectable_value(&mut settings.ai_agent_mode, true, "AI Agent").changed();
        });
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
            egui::ComboBox::from_id_salt("ai_model").selected_text(model.as_str()).width(ui.available_width()).show_ui(ui, |ui| {
                for name in ai::models(provider) {
                    changed |= ui.selectable_value(model, name.to_string(), *name).changed();
                }
            });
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
        if settings.ai_agent_mode {
            self.agent.show(ui, provider, &model, self.token.trim(), style);
            return error;
        }

        let mut send = false;
        let mut retry = false;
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
                if ui.button("Hapus obrolan").clicked() { self.messages.clear(); self.pending = None; self.alive = None; self.status.clear(); }
                if self.pending.is_some() { ui.spinner(); }
            });
            if !self.status.is_empty() { ui.label(RichText::new(&self.status).small()); }
        });
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            for (n, m) in self.messages.iter().enumerate() {
                ui.push_id(n, |ui| {
                    let who = match m.role { Role::User => "Anda", Role::Assistant => "AI", Role::Error => "Galat" };
                    if m.role == Role::User {
                        user_bubble(ui, &m.text);
                        return;
                    }
                    ui.horizontal(|ui| {
                        ui.strong(who);
                        if m.role == Role::Assistant && ui.small_button("Salin semua").clicked() { ui.output_mut(|o| o.copied_text = m.text.clone()); }
                    });
                    match m.role {
                        Role::Assistant => markdown::show(ui, &m.text, style),
                        Role::User => {}
                        Role::Error => {
                            let text = RichText::new(&m.text).color(ui.visuals().error_fg_color);
                            ui.add(egui::Label::new(text).wrap().selectable(true));
                            let last = n + 1 == self.messages.len() && self.pending.is_none();
                            retry |= last && !self.token.trim().is_empty() && ui.button("Coba lagi").clicked();
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });
        if send { self.send(ui.ctx(), provider, &model, file); }
        else if retry {
            self.messages.pop();
            self.request(ui.ctx(), provider, &model);
        }
        error
    }
}

/// Di tema terang warna isian kontrol hampir sama dengan panel; beri garis tepi.
fn outline_controls(ui: &mut egui::Ui) {
    let visuals = ui.visuals_mut();
    let line = egui::Stroke::new(1.0_f32, visuals.text_color().gamma_multiply(0.45));
    visuals.widgets.inactive.bg_stroke = line;
    visuals.widgets.noninteractive.bg_stroke = line;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, visuals.text_color().gamma_multiply(0.8));
}

/// Pertanyaan pengguna sebagai gelembung di sisi kanan.
fn user_bubble(ui: &mut egui::Ui, text: &str) {
    let padding = egui::vec2(10.0, 7.0);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().strong_text_color();
    let width = ui.available_width() * 0.85 - padding.x * 2.0;
    let galley = ui.fonts(|f| f.layout(text.to_string(), font, color, width));
    let size = galley.size() + padding * 2.0;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), size.y), egui::Layout::right_to_left(egui::Align::Min), |ui| {
        // Sisakan ruang untuk scrollbar.
        ui.add_space(10.0);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect(rect, 10.0, ui.visuals().extreme_bg_color, ui.visuals().widgets.inactive.bg_stroke);
        ui.put(rect.shrink2(padding), egui::Label::new(galley).selectable(true));
    });
}
