//! Pembuatan file/folder baru dari Explorer.
use std::path::{Component, Path, PathBuf};

/// Buat file atau folder di bawah `base`. Nama boleh bertingkat (`css/style.css`),
/// tetapi tidak boleh keluar dari `base` dan tidak pernah menimpa yang sudah ada.
pub fn create_entry(base: &Path, name: &str, is_dir: bool) -> Result<PathBuf, String> {
    let name = name.trim();
    let relative = Path::new(name);
    if name.is_empty() || !relative.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err("Nama tidak valid".into());
    }
    let path = base.join(relative);
    if path.exists() { return Err(format!("\"{name}\" sudah ada")); }
    let made = if is_dir {
        std::fs::create_dir_all(&path)
    } else {
        path.parent().map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map(drop))
    };
    made.map(|()| path).map_err(|e| format!("Gagal membuat \"{name}\": {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buat_tanpa_menimpa_dan_tanpa_keluar_folder() {
        let base = std::env::temp_dir().join(format!("patra-explorer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        assert!(std::fs::create_dir_all(&base).is_ok());
        assert!(create_entry(&base, "css/style.css", false).is_ok_and(|p| p.is_file()));
        assert!(create_entry(&base, "img", true).is_ok_and(|p| p.is_dir()));
        assert!(create_entry(&base, "css/style.css", false).is_err());
        for bad in ["", "  ", "../x", "a/../../x", "/etc/x"] { assert!(create_entry(&base, bad, false).is_err(), "{bad}"); }
        let _ = std::fs::remove_dir_all(&base);
    }
}
