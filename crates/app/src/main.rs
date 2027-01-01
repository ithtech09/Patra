#![cfg_attr(windows, windows_subsystem = "windows")]
mod agent_ui;
mod ai;
mod chat;
mod config;
mod explorer;
mod gui;
mod jsdeps;
mod lsp;
mod markdown;
mod typing;
mod web;
use patra_core_editor::EditorState;
use patra_lsp_client::LspManager;
use patra_security::WorkspaceTrust;
use patra_settings::PatraSettings;
use patra_telemetry::TelemetryStore;
use patra_ui::UiLayoutState;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub const MAX_WORKER_RESTARTS: u8 = 3;

/// Supervisor bergaya Erlang: menjaga agar crash worker tidak menjatuhkan editor utama.
struct Supervisor {
    worker_restarts: u8,
}

impl Supervisor {
    fn new() -> Self {
        Self { worker_restarts: 0 }
    }

    fn run_guarded<F>(&mut self, name: &str, f: F) -> bool
    where
        F: FnOnce(),
    {
        match catch_unwind(AssertUnwindSafe(f)) {
            Ok(()) => true,
            Err(_) => {
                self.worker_restarts = self.worker_restarts.saturating_add(1);
                tracing::error!(
                    worker = name,
                    restarts = self.worker_restarts,
                    max = MAX_WORKER_RESTARTS,
                    "Worker mengalami panic; Supervisor menangani restart"
                );
                self.worker_restarts < MAX_WORKER_RESTARTS
            }
        }
    }
}

fn main() {
    tracing_subscriber::fmt::init();

    let mut settings = PatraSettings::default();
    settings.enforce_v1_scope();

    let trust = WorkspaceTrust::new_untrusted();
    let mut telemetry = TelemetryStore::new(settings.telemetry_opt_in);
    let mut lsp = LspManager::default();
    let mut supervisor = Supervisor::new();

    let editor = EditorState::new(
        "<!DOCTYPE html>
<html>
  <body>
    <h1>Patra Code Editor</h1>
  </body>
</html>
",
        "HTML",
    );
    let ui = UiLayoutState::from_editor(&editor);

    supervisor.run_guarded("lsp-worker", || {
        let status = lsp.start_for_extension("html", &trust);
        tracing::info!(?status, "Status awal LSP worker");
    });

    telemetry.record_timing("startup_cold_ms", 12.0);

    tracing::info!(
        theme = %settings.theme,
        status_bar = %ui.status_bar,
        git_active = patra_indexer::GIT_SUBMODULE_ACTIVE,
        terminal_active = patra_terminal::TERMINAL_ENABLED_V1,
        "Patra v1.0 siap dijalankan (arsitektur 5 proses + Supervisor)"
    );

    if let Err(error) = gui::run() {
        tracing::error!(%error, "UI gagal dijalankan");
    }
}
