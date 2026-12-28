use patra_security::WorkspaceTrust;
use patra_syntax::detect_language_by_ext;
use std::time::Duration;

pub const LSP_CACHE_TTL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspStatus {
    DisabledRestricted,
    DisabledAfterCrashes,
    Running { server: &'static str },
    Idle,
}

#[derive(Debug)]
pub struct LspManager {
    pub status: LspStatus,
    pub crash_count: u8,
}

impl Default for LspManager {
    fn default() -> Self {
        Self {
            status: LspStatus::Idle,
            crash_count: 0,
        }
    }
}

impl LspManager {
    pub fn start_for_extension(&mut self, ext: &str, trust: &WorkspaceTrust) -> &LspStatus {
        if !trust.allows_lsp() {
            self.status = LspStatus::DisabledRestricted;
            return &self.status;
        }
        if self.crash_count >= 3 {
            self.status = LspStatus::DisabledAfterCrashes;
            return &self.status;
        }
        if let Some(spec) = detect_language_by_ext(ext) {
            tracing::info!(server = spec.lsp_server, "Menyiapkan worker LSP");
            self.status = LspStatus::Running {
                server: spec.lsp_server,
            };
        }
        &self.status
    }

    pub fn record_crash(&mut self) -> bool {
        self.crash_count = self.crash_count.saturating_add(1);
        if self.crash_count >= 3 {
            self.status = LspStatus::DisabledAfterCrashes;
            false // jangan restart lagi
        } else {
            true // boleh restart
        }
    }
}
