//! Pengaturan tersimpan (font, AI) dan daftar font editor.
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};
use patra_settings::PatraSettings;
use std::path::PathBuf;

/// Maksimal 3 jenis font editor.
pub const FONTS: [&str; 3] = ["JetBrains Mono", "Fira Code", "Hack"];
pub const FONT_SIZES: std::ops::RangeInclusive<f32> = 10.0..=28.0;

pub fn dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir).join("Patra")
}

pub fn load() -> PatraSettings {
    let mut s = PatraSettings::load_from_path(&dir().join("settings.json")).unwrap_or_default();
    s.enforce_v1_scope();
    if !FONTS.contains(&s.font_family.as_str()) { s.font_family = FONTS[0].into(); }
    s.font_size = if s.font_size.is_finite() { s.font_size.clamp(*FONT_SIZES.start(), *FONT_SIZES.end()) } else { 14.0 };
    s
}

pub fn save(s: &PatraSettings) -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    std::fs::write(dir().join("settings.json"), serde_json::to_vec_pretty(s)?)
}

fn token_path(provider: &str) -> PathBuf { dir().join(format!("ai_token_{provider}")) }

pub fn load_token(provider: &str) -> Option<String> {
    std::fs::read_to_string(token_path(provider)).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// `None` menghapus token yang tersimpan. File hanya bisa dibaca pemiliknya (Unix).
pub fn store_token(provider: &str, token: Option<&str>) -> std::io::Result<()> {
    let path = token_path(provider);
    let Some(token) = token.filter(|t| !t.is_empty()) else {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    };
    std::fs::create_dir_all(dir())?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(path)?, token.as_bytes())
}

/// Semua font didaftarkan sekali, sehingga ganti font terjadi seketika.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(FONTS[0].into(), FontData::from_static(include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf")));
    fonts.font_data.insert(FONTS[1].into(), FontData::from_static(include_bytes!("../../../assets/fonts/FiraCode-Regular.ttf")));
    let fallback = fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    for name in FONTS {
        let mut chain = fallback.clone();
        // "Hack" sudah menjadi font bawaan pertama.
        if fonts.font_data.contains_key(name) { chain.insert(0, name.into()); }
        fonts.families.insert(FontFamily::Name(name.into()), chain);
    }
    ctx.set_fonts(fonts);
}

pub fn font(s: &PatraSettings) -> FontId { FontId::new(s.font_size, FontFamily::Name(s.font_family.as_str().into())) }
