use sha2::{Digest, Sha256};
use std::path::Path;
use thiserror::Error;

pub const MAX_FILE_SIZE_AUTO_OPEN_BYTES: u64 = 500 * 1024 * 1024; // 500 MB
pub const UNICODE_BIDI_OVERRIDE: char = '\u{202E}';

/// Blocklist file sensitif untuk Indexer & LSP.
pub const SECRET_BLOCKLIST_PATTERNS: &[&str] = &[".env", "id_rsa", ".pem"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustMode {
    Restricted,
    Trusted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceTrust {
    mode: TrustMode,
}

impl WorkspaceTrust {
    /// Folder baru dari luar/internet wajib masuk RESTRICTED MODE.
    pub fn new_untrusted() -> Self {
        Self {
            mode: TrustMode::Restricted,
        }
    }

    pub fn mode(&self) -> TrustMode {
        self.mode
    }

    pub fn approve(&mut self) {
        self.mode = TrustMode::Trusted;
    }

    pub fn allows_lsp(&self) -> bool {
        self.mode == TrustMode::Trusted
    }

    pub fn allows_extensions(&self) -> bool {
        self.mode == TrustMode::Trusted
    }
}

#[derive(Debug, Error)]
pub enum FileSecurityError {
    #[error("file melebihi batas 500 MB ({0} bytes); butuh konfirmasi pengguna")]
    ExceedsSizeLimit(u64),
    #[error("file terdeteksi sebagai binary; buka di Hex Viewer")]
    BinaryFileDetected,
}

pub fn is_secret_path(path: &Path) -> bool {
    let name = match path.file_name().and_then(|s| s.to_str()) {
        Some(n) => n.to_lowercase(),
        None => return false,
    };
    name == ".env"
        || name.starts_with(".env.")
        || name == "id_rsa"
        || name.ends_with(".pem")
}

/// Cek magic bytes sederhana sebelum parsing teks.
pub fn is_likely_binary(sample: &[u8]) -> bool {
    if sample.is_empty() {
        return false;
    }
    // Null byte adalah indikator kuat binary
    if sample.contains(&0u8) {
        return true;
    }
    // Magic bytes umum: ELF, PNG, ZIP, PDF
    const MAGIC: &[&[u8]] = &[
        b"\x7fELF",
        b"\x89PNG\r\n\x1a\n",
        b"PK\x03\x04",
        b"%PDF-",
    ];
    MAGIC.iter().any(|m| sample.starts_with(m))
}

pub fn check_file_before_open(size_bytes: u64, head_bytes: &[u8]) -> Result<(), FileSecurityError> {
    if size_bytes > MAX_FILE_SIZE_AUTO_OPEN_BYTES {
        return Err(FileSecurityError::ExceedsSizeLimit(size_bytes));
    }
    if is_likely_binary(head_bytes) {
        return Err(FileSecurityError::BinaryFileDetected);
    }
    Ok(())
}

/// Mengembalikan indeks karakter yang mengandung serangan Unicode U+202E (RLO).
pub fn find_unicode_rlo_positions(text: &str) -> Vec<usize> {
    text.char_indices()
        .filter_map(|(idx, ch)| if ch == UNICODE_BIDI_OVERRIDE { Some(idx) } else { None })
        .collect()
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let hex_str: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    hex_str.eq_ignore_ascii_case(expected_hex)
}
