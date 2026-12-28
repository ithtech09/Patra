use patra_core_editor::EditorState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum UiError {
    #[error("gagal memuat tema: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON tema tidak valid: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeDefinition {
    pub name: String,
    pub variant: String,
    pub is_default: bool,
    pub colors: BTreeMap<String, String>,
    pub syntax: BTreeMap<String, String>,
}

impl ThemeDefinition {
    pub fn load(path: &Path) -> Result<Self, UiError> {
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }
}

/// Struktur UI sesuai WIREFRAME_APP.pdf (GPUI + wgpu target).
#[derive(Debug, Clone)]
pub struct UiLayoutState {
    pub menu_items: Vec<(&'static str, bool)>,
    pub activity_bar: Vec<(&'static str, bool)>,
    pub tabs: Vec<String>,
    pub active_tab: usize,
    pub sidebar_visible: bool,
    pub minimap_enabled: bool,
    pub command_palette_open: bool,
    pub status_bar: String,
}

impl UiLayoutState {
    pub fn from_editor(editor: &EditorState) -> Self {
        let cursor = editor.primary_cursor();
        Self {
            menu_items: vec![
                ("File", true),
                ("Edit", true),
                ("View", true),
                ("Terminal", false), // DRAFT / non-aktif v1.0
                ("Help", true),
            ],
            activity_bar: vec![
                ("Explorer", true),
                ("AI Agent", false), // DRAFT / non-aktif v1.0
                ("Git", false),      // DRAFT / non-aktif v1.0
                ("Debug", false),    // Minimal / Future
                ("Setting", true),
            ],
            tabs: vec![
                "Index.html".to_string(),
                "Style.css".to_string(),
                "Main.js".to_string(),
            ],
            active_tab: 0,
            sidebar_visible: !editor.zen_mode,
            minimap_enabled: true,
            command_palette_open: false,
            status_bar: format!(
                "Ln {}, Col {}  |  {}  |  {}",
                cursor.line, cursor.column, editor.encoding, editor.language_id
            ),
        }
    }
}
