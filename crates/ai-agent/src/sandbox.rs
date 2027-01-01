//! Pembatas folder proyek. Semua path dari model wajib lewat [`Sandbox::resolve`].
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Sandbox {
    /// Path kanonik, dipakai untuk semua operasi disk.
    root: PathBuf,
    /// Path seperti yang dipilih pengguna, dipakai untuk melapor ke editor.
    shown: PathBuf,
    backup: PathBuf,
}

const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

/// Berkas rahasia dan data kontrol versi tidak boleh dibaca maupun diubah.
pub(crate) fn is_protected(name: &str) -> bool {
    let n = name.to_lowercase();
    matches!(n.as_str(), ".git" | ".ssh" | ".gnupg" | ".npmrc" | ".netrc")
        || n.starts_with(".env") || n.starts_with("id_rsa") || n.starts_with("id_ed25519")
        || [".pem", ".key", ".pfx", ".p12"].iter().any(|e| n.ends_with(e))
        || patra_security::is_secret_path(Path::new(&n))
}

fn check_name(part: &str) -> Result<(), String> {
    let stem = part.split('.').next().unwrap_or("").trim_end().to_lowercase();
    let device = RESERVED.contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    // Windows membuang titik/spasi di akhir nama, sehingga `.env.` sama dengan `.env`.
    if part == ".." { return Err("path tidak boleh memakai `..`".into()); }
    if part.ends_with(['.', ' ']) || device || part.chars().any(|c| c.is_control() || "<>:\"|?*".contains(c)) {
        return Err(format!("nama `{part}` tidak diizinkan"));
    }
    Ok(())
}

impl Sandbox {
    /// `backup` harus berada di luar folder proyek.
    pub fn new(root: &Path, backup: &Path) -> Result<Self, String> {
        let real = root.canonicalize().map_err(|e| format!("folder proyek tidak bisa dibuka: {e}"))?;
        if !real.is_dir() { return Err("folder proyek tidak valid".into()); }
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).and_then(|h| PathBuf::from(h).canonicalize().ok());
        if real.parent().is_none() || home.is_some_and(|h| h.starts_with(&real)) {
            return Err("AI Agent menolak drive utama atau folder pengguna; buka folder proyek yang spesifik".into());
        }
        if backup.starts_with(&real) || backup.starts_with(root) { return Err("folder cadangan berada di dalam proyek".into()); }
        Ok(Self { root: real, shown: root.to_path_buf(), backup: backup.to_path_buf() })
    }

    pub(crate) fn root(&self) -> &Path { &self.root }
    pub(crate) fn backup(&self) -> &Path { &self.backup }

    /// Path untuk editor (awalan sama dengan yang dipakai Explorer).
    pub fn shown(&self, real: &Path) -> PathBuf {
        real.strip_prefix(&self.root).map_or_else(|_| real.to_path_buf(), |r| if r.as_os_str().is_empty() { self.shown.clone() } else { self.shown.join(r) })
    }

    /// Ubah path relatif menjadi path nyata di dalam proyek, atau tolak.
    pub fn resolve(&self, relative: &str) -> Result<PathBuf, String> {
        if relative.starts_with(['/', '\\']) { return Err("gunakan path relatif terhadap folder proyek".into()); }
        let mut path = self.root.clone();
        let mut missing = false;
        for part in relative.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
            check_name(part)?;
            path.push(part);
            if missing { continue; }
            match std::fs::symlink_metadata(&path) {
                Ok(m) if m.file_type().is_symlink() => return Err("symlink/junction tidak diizinkan".into()),
                // Nama asli dari disk (menangkal nama pendek 8.3 dan beda huruf besar).
                Ok(_) => path = path.canonicalize().map_err(|e| e.to_string())?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => missing = true,
                Err(e) => return Err(e.to_string()),
            }
        }
        let inside = path.strip_prefix(&self.root).map_err(|_| "path keluar dari folder proyek".to_string())?;
        if inside.components().any(|c| is_protected(&c.as_os_str().to_string_lossy())) {
            return Err("file rahasia atau folder terlindungi (.env, kunci, .git)".into());
        }
        Ok(path)
    }
}
