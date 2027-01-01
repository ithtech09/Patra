use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("gagal membaca konfigurasi: {0}")]
    Io(#[from] std::io::Error),
    #[error("format JSON tidak valid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("format TOML tidak valid: {0}")]
    Toml(#[from] toml::de::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AutosaveMode {
    AfterDelay { delay_ms: u64 },
    OnFocusChange,
    Off,
}

impl Default for AutosaveMode {
    fn default() -> Self {
        Self::AfterDelay { delay_ms: 500 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PatraSettings {
    pub theme: String,
    pub font_family: String,
    pub font_size: f32,
    pub word_wrap: bool,
    pub minimap_enabled: bool,
    pub indent_guides: bool,
    pub autosave: AutosaveMode,
    pub wal_flush_ms: u64,
    pub ghost_text_enabled: bool,
    pub format_on_save: bool,
    pub telemetry_opt_in: bool,
    /// Fitur berstatus DRAFT / non-aktif di v1.0
    pub git_enabled: bool,
    pub terminal_enabled: bool,
    /// AI Chat: pelengkap, non-aktif sampai pengguna mengaktifkannya.
    pub ai_agent_enabled: bool,
    /// `false` = AI Chat, `true` = AI Agent.
    pub ai_agent_mode: bool,
    /// `gemini` atau `openai`. Token API tidak disimpan di struct ini.
    pub ai_provider: String,
    pub gemini_model: String,
    pub openai_model: String,
}

impl Default for PatraSettings {
    fn default() -> Self {
        Self {
            theme: "one-dark-pro".to_string(),
            font_family: "JetBrains Mono".to_string(),
            font_size: 13.5,
            word_wrap: false,
            minimap_enabled: true,
            indent_guides: true,
            autosave: AutosaveMode::default(),
            wal_flush_ms: 50,
            ghost_text_enabled: false,
            format_on_save: true,
            telemetry_opt_in: false,
            git_enabled: false,
            terminal_enabled: false,
            ai_agent_enabled: false,
            ai_agent_mode: false,
            ai_provider: "gemini".to_string(),
            gemini_model: "gemini-3.8-flash".to_string(),
            openai_model: "gpt-6-luna".to_string(),
        }
    }
}

impl PatraSettings {
    pub fn load_from_path(path: &Path) -> Result<Self, SettingsError> {
        let raw = std::fs::read_to_string(path)?;
        match path.extension().and_then(|s| s.to_str()) {
            Some("toml") => Ok(toml::from_str(&raw)?),
            _ => Ok(serde_json::from_str(&raw)?),
        }
    }

    pub fn enforce_v1_scope(&mut self) {
        // PRD v1.0: Git dan Terminal wajib non-aktif. AI Chat mengikuti pilihan pengguna.
        self.git_enabled = false;
        self.terminal_enabled = false;
    }
}
