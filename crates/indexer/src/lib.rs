use memchr::memmem;
use patra_security::is_secret_path;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

/// Status modul Git: DRAFT / tidak aktif pada v1.0.
pub const GIT_SUBMODULE_ACTIVE: bool = false;

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub path: PathBuf,
    pub line: usize,
    pub preview: String,
}

pub fn should_index_file(path: &Path) -> bool {
    if is_secret_path(path) {
        return false;
    }
    !path.components().any(|c| c.as_os_str() == ".git" || c.as_os_str() == "node_modules")
}

/// Pencarian cepat paralel menggunakan `memchr` + `rayon`.
pub fn search_in_memory(files: &[(PathBuf, String)], needle: &str) -> Vec<SearchHit> {
    if needle.is_empty() {
        return Vec::new();
    }
    let finder = memmem::Finder::new(needle.as_bytes());
    files
        .par_iter()
        .filter(|(path, _)| should_index_file(path))
        .flat_map(|(path, content)| {
            content
                .lines()
                .enumerate()
                .filter_map(|(idx, line)| {
                    finder.find(line.as_bytes()).map(|_| SearchHit {
                        path: path.clone(),
                        line: idx + 1,
                        preview: line.to_string(),
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
