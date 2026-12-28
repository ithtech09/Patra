use patra_core_buffer::WalLogger;
use patra_syntax::detect_language_by_ext;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FormatError {
    #[error("bahasa tidak didukung untuk format: {0}")]
    UnsupportedLanguage(String),
    #[error("gagal menyimpan ke WAL: {0}")]
    Wal(#[from] patra_core_buffer::BufferError),
}

/// Flow format aman sesuai patra_skills.md:
/// ketik -> WAL -> format di worker -> validasi -> baru tulis ke disk.
pub fn safe_format_pipeline(
    ext: &str,
    input: &str,
    wal: &WalLogger,
) -> Result<(String, &'static str), FormatError> {
    wal.append_snapshot(input)?;
    let Some(spec) = detect_language_by_ext(ext) else {
        return Err(FormatError::UnsupportedLanguage(ext.to_string()));
    };
    // Placeholder normalisasi trailing whitespace yang aman & deterministik
    let formatted = input
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("
");
    Ok((formatted, spec.formatter))
}
