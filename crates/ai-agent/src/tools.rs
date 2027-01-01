//! Enam operasi yang boleh dilakukan agent: daftar, baca, buat file, buat folder, ubah, hapus.
use crate::sandbox::{is_protected, Sandbox};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_READ: u64 = 200 * 1024;
const MAX_WRITE: usize = 512 * 1024;
const MAX_LIST: usize = 400;
const MAX_DELETE_ENTRIES: usize = 500;
const MAX_DELETE_BYTES: u64 = 50 * 1024 * 1024;
const SKIPPED: [&str; 4] = [".git", "node_modules", "target", "vendor"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    List { path: String },
    Read { path: String },
    CreateFile { path: String, content: String },
    CreateFolder { path: String },
    Update { path: String, content: String },
    Delete { path: String },
}

/// Yang ditampilkan kepada pengguna sebelum perubahan disetujui.
#[derive(Debug, Clone)]
pub struct Preview {
    pub title: String,
    pub detail: String,
    /// Path (versi editor) yang akan berubah.
    pub target: PathBuf,
    pub destructive: bool,
}

/// `(nama, keterangan, argumen wajib)`.
pub(crate) const TOOLS: [(&str, &str, &[&str]); 6] = [
    ("list_dir", "Daftar isi folder proyek secara rekursif. path \"\" berarti akar proyek.", &["path"]),
    ("read_file", "Baca isi file teks.", &["path"]),
    ("create_file", "Buat file BARU beserta isinya. Gagal bila sudah ada.", &["path", "content"]),
    ("create_folder", "Buat folder baru.", &["path"]),
    ("update_file", "Ganti SELURUH isi file yang sudah ada.", &["path", "content"]),
    ("delete", "Hapus file atau folder (dipindahkan ke cadangan).", &["path"]),
];

impl Action {
    pub fn parse(name: &str, args: &Value) -> Result<Self, String> {
        let get = |key: &str| args[key].as_str().map(String::from).ok_or_else(|| format!("argumen `{key}` wajib berupa teks"));
        let path = get("path")?;
        Ok(match name {
            "list_dir" => Self::List { path },
            "read_file" => Self::Read { path },
            "create_file" => Self::CreateFile { path, content: get("content")? },
            "create_folder" => Self::CreateFolder { path },
            "update_file" => Self::Update { path, content: get("content")? },
            "delete" => Self::Delete { path },
            other => return Err(format!("alat `{other}` tidak tersedia")),
        })
    }

    pub fn path(&self) -> &str {
        match self {
            Self::List { path } | Self::Read { path } | Self::CreateFile { path, .. }
            | Self::CreateFolder { path } | Self::Update { path, .. } | Self::Delete { path } => path,
        }
    }

    pub fn mutates(&self) -> bool { !matches!(self, Self::List { .. } | Self::Read { .. }) }

    pub fn label(&self) -> String {
        let verb = match self {
            Self::List { .. } => "Lihat folder", Self::Read { .. } => "Baca", Self::CreateFile { .. } => "Buat file",
            Self::CreateFolder { .. } => "Buat folder", Self::Update { .. } => "Ubah file", Self::Delete { .. } => "Hapus",
        };
        format!("{verb}: {}", if self.path().is_empty() { "." } else { self.path() })
    }

    /// Validasi lengkap tanpa mengubah apa pun.
    fn check(&self, sandbox: &Sandbox) -> Result<PathBuf, String> {
        let path = sandbox.resolve(self.path())?;
        if self.mutates() && path == sandbox.root() { return Err("akar proyek tidak boleh diubah atau dihapus".into()); }
        match self {
            Self::List { .. } if !path.is_dir() => Err("bukan folder".into()),
            Self::Read { .. } | Self::Update { .. } if !path.is_file() => Err("file tidak ditemukan".into()),
            Self::CreateFile { .. } | Self::CreateFolder { .. } if path.exists() => Err("sudah ada; gunakan update_file untuk mengubah".into()),
            Self::CreateFile { content, .. } | Self::Update { content, .. } if content.len() > MAX_WRITE => Err("isi melebihi 512 KB".into()),
            Self::Delete { .. } if !path.exists() => Err("tidak ditemukan".into()),
            _ => Ok(path),
        }
    }

    pub fn preview(&self, sandbox: &Sandbox) -> Result<Preview, String> {
        let path = self.check(sandbox)?;
        let detail = match self {
            Self::CreateFile { content, .. } => content.clone(),
            Self::Update { content, .. } => {
                let old = std::fs::metadata(&path).map_or(0, |m| m.len());
                format!("Ukuran lama {old} byte, baru {} byte.\n\nISI BARU:\n{content}", content.len())
            }
            Self::Delete { .. } => {
                let entries = survey(&path)?;
                let names: Vec<String> = entries.iter().take(30).map(|p| relative(sandbox, p)).collect();
                format!("{} item akan dipindahkan ke cadangan:\n{}", entries.len(), names.join("\n"))
            }
            _ => String::new(),
        };
        Ok(Preview { title: self.label(), detail, target: sandbox.shown(&path), destructive: matches!(self, Self::Delete { .. }) })
    }

    /// Jalankan. Validasi diulang tepat sebelum menyentuh disk.
    pub fn execute(&self, sandbox: &Sandbox) -> Result<Value, String> {
        let path = self.check(sandbox)?;
        let io = |e: std::io::Error| e.to_string();
        Ok(match self {
            Self::List { .. } => {
                let mut out = Vec::new();
                list(sandbox, &path, 0, &mut out).map_err(io)?;
                let truncated = out.len() >= MAX_LIST;
                json!({"entries": out, "truncated": truncated})
            }
            Self::Read { .. } => {
                if std::fs::metadata(&path).map_err(io)?.len() > MAX_READ { return Err("file di atas 200 KB".into()); }
                let bytes = std::fs::read(&path).map_err(io)?;
                if patra_security::is_likely_binary(&bytes) { return Err("file biner tidak bisa dibaca".into()); }
                json!({"content": String::from_utf8(bytes).map_err(|_| "file bukan UTF-8".to_string())?})
            }
            Self::CreateFile { content, .. } => {
                if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(io)?; }
                let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(io)?;
                std::io::Write::write_all(&mut file, content.as_bytes()).map_err(io)?;
                json!({"ok": true})
            }
            Self::CreateFolder { .. } => {
                std::fs::create_dir_all(&path).map_err(io)?;
                json!({"ok": true})
            }
            Self::Update { content, .. } => {
                let saved = backup_path(sandbox, &path)?;
                std::fs::copy(&path, &saved).map_err(io)?;
                // Tulis ke file sementara lalu ganti nama, agar tidak pernah setengah tertulis.
                let temp = path.with_file_name(format!(".patra-agent-{}.tmp", std::process::id()));
                let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(io)?;
                let written = std::io::Write::write_all(&mut file, content.as_bytes())
                    .and_then(|()| file.set_permissions(std::fs::metadata(&path)?.permissions()));
                drop(file);
                if let Err(e) = written.and_then(|()| std::fs::rename(&temp, &path)) {
                    let _ = std::fs::remove_file(&temp);
                    return Err(e.to_string());
                }
                json!({"ok": true, "backup": saved.display().to_string()})
            }
            Self::Delete { .. } => {
                let entries = survey(&path)?;
                let saved = backup_path(sandbox, &path)?;
                if std::fs::rename(&path, &saved).is_err() {
                    // Beda drive: salin dulu seluruhnya, baru hapus.
                    for source in &entries {
                        let dest = source.strip_prefix(&path).map_or_else(|_| saved.clone(), |r| if r.as_os_str().is_empty() { saved.clone() } else { saved.join(r) });
                        if source.is_dir() { std::fs::create_dir_all(dest).map_err(io)?; } else { std::fs::copy(source, dest).map_err(io)?; }
                    }
                    if path.is_dir() { std::fs::remove_dir_all(&path).map_err(io)?; } else { std::fs::remove_file(&path).map_err(io)?; }
                }
                json!({"ok": true, "backup": saved.display().to_string()})
            }
        })
    }
}

fn relative(sandbox: &Sandbox, path: &Path) -> String {
    path.strip_prefix(sandbox.root()).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

fn list(sandbox: &Sandbox, dir: &Path, depth: usize, out: &mut Vec<String>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if out.len() >= MAX_LIST { break; }
        let kind = entry.file_type()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if kind.is_symlink() || is_protected(&name) { continue; }
        let is_dir = kind.is_dir();
        out.push(format!("{}{}", relative(sandbox, &entry.path()), if is_dir { "/" } else { "" }));
        if is_dir && depth < 6 && !SKIPPED.contains(&name.as_str()) { list(sandbox, &entry.path(), depth + 1, out)?; }
    }
    Ok(())
}

/// Semua item yang akan terhapus (induk sebelum anak). Menolak bila ada yang terlindungi.
fn survey(path: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = vec![path.to_path_buf()];
    let (mut next, mut bytes) = (0, 0u64);
    while next < found.len() {
        let item = found[next].clone();
        next += 1;
        let meta = std::fs::symlink_metadata(&item).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() { return Err("folder berisi symlink/junction; hapus manual".into()); }
        if meta.is_dir() {
            for entry in std::fs::read_dir(&item).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if is_protected(&entry.file_name().to_string_lossy()) { return Err("folder berisi file terlindungi (.env, kunci, .git); hapus manual".into()); }
                found.push(entry.path());
            }
        } else {
            bytes += meta.len();
        }
        if found.len() > MAX_DELETE_ENTRIES || bytes > MAX_DELETE_BYTES { return Err("terlalu besar untuk dihapus agent; hapus manual".into()); }
    }
    Ok(found)
}

fn backup_path(sandbox: &Sandbox, path: &Path) -> Result<PathBuf, String> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let target = sandbox.backup().join(stamp.to_string()).join(path.strip_prefix(sandbox.root()).map_err(|_| "path di luar proyek".to_string())?);
    if let Some(parent) = target.parent() { std::fs::create_dir_all(parent).map_err(|e| format!("gagal membuat cadangan: {e}"))?; }
    Ok(target)
}
