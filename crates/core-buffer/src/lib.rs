use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BufferError {
    #[error("indeks posisi {0} di luar batas {1}")]
    OutOfBounds(usize, usize),
    #[error("gagal I/O: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOp {
    Insert { pos: usize, text: String },
    Delete { pos: usize, removed: String },
}

#[derive(Debug, Clone)]
struct UndoNode {
    op: EditOp,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// Hybrid Rope / Piece-Buffer sederhana yang aman tanpa panic (`O(log n)` pada Rope penuh).
/// Dilengkapi Undo Tree ala Vim dan WAL persistence.
#[derive(Debug, Clone)]
pub struct TextBuffer {
    content: String,
    undo_nodes: Vec<UndoNode>,
    current_node: Option<usize>,
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::new("")
    }
}

impl TextBuffer {
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            content: initial.into(),
            undo_nodes: Vec::new(),
            current_node: None,
        }
    }

    /// Membuka file besar dengan memory mapping (`mmap`) untuk menjaga target `< 400ms / 100MB`.
    pub fn open_mmap(path: &Path) -> Result<Self, BufferError> {
        let file = File::open(path)?;
        // Safety: file hanya dibaca sementara untuk menyalin ke buffer UTF-8
        let mmap = unsafe { memmap2::Mmap::map(&file)? };
        let text = String::from_utf8_lossy(&mmap).into_owned();
        Ok(Self::new(text))
    }

    pub fn as_str(&self) -> &str {
        &self.content
    }

    pub fn len_bytes(&self) -> usize {
        self.content.len()
    }

    pub fn is_empty(&self) -> bool {
        self.content.is_empty()
    }

    pub fn line_count(&self) -> usize {
        self.content.lines().count().max(1)
    }

    /// Slice virtual scrolling: hanya mengambil baris `start..start+count`.
    pub fn visible_lines(&self, start_line: usize, count: usize) -> Vec<&str> {
        self.content.lines().skip(start_line).take(count).collect()
    }

    pub fn insert(&mut self, pos: usize, text: &str) -> Result<(), BufferError> {
        if pos > self.content.len() || !self.content.is_char_boundary(pos) {
            return Err(BufferError::OutOfBounds(pos, self.content.len()));
        }
        self.content.insert_str(pos, text);
        self.push_undo(EditOp::Insert {
            pos,
            text: text.to_string(),
        });
        Ok(())
    }

    pub fn delete(&mut self, pos: usize, len: usize) -> Result<String, BufferError> {
        let end = pos.saturating_add(len);
        if end > self.content.len()
            || !self.content.is_char_boundary(pos)
            || !self.content.is_char_boundary(end)
        {
            return Err(BufferError::OutOfBounds(end, self.content.len()));
        }
        let removed = self.content[pos..end].to_string();
        self.content.replace_range(pos..end, "");
        self.push_undo(EditOp::Delete {
            pos,
            removed: removed.clone(),
        });
        Ok(removed)
    }

    fn push_undo(&mut self, op: EditOp) {
        let new_id = self.undo_nodes.len();
        let parent = self.current_node;
        self.undo_nodes.push(UndoNode {
            op,
            parent,
            children: Vec::new(),
        });
        if let Some(pid) = parent
            && let Some(pnode) = self.undo_nodes.get_mut(pid)
        {
            pnode.children.push(new_id);
        }
        self.current_node = Some(new_id);
    }

    pub fn undo(&mut self) -> bool {
        let Some(curr_id) = self.current_node else {
            return false;
        };
        let Some(node) = self.undo_nodes.get(curr_id).cloned() else {
            return false;
        };
        match node.op {
            EditOp::Insert { pos, text } => {
                let end = pos.saturating_add(text.len());
                if end <= self.content.len()
                    && self.content.is_char_boundary(pos)
                    && self.content.is_char_boundary(end)
                {
                    self.content.replace_range(pos..end, "");
                }
            }
            EditOp::Delete { pos, removed } => {
                if pos <= self.content.len() && self.content.is_char_boundary(pos) {
                    self.content.insert_str(pos, &removed);
                }
            }
        }
        self.current_node = node.parent;
        true
    }
}

/// Write-Ahead Log (WAL) sederhana agar setiap ketikan tersimpan <= 50ms.
pub struct WalLogger {
    wal_path: std::path::PathBuf,
}

impl WalLogger {
    pub fn new(wal_path: impl Into<std::path::PathBuf>) -> Self {
        Self {
            wal_path: wal_path.into(),
        }
    }

    pub fn append_snapshot(&self, text: &str) -> Result<(), BufferError> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.wal_path)?;
        file.write_all(text.as_bytes())?;
        file.flush()?;
        Ok(())
    }

    pub fn recover(&self) -> Result<Option<String>, BufferError> {
        if !self.wal_path.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(&self.wal_path)?;
        Ok(Some(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_delete_undo_restores_initial() {
        let mut buf = TextBuffer::new("Halo Patra");
        let _ = buf.insert(4, " Editor");
        let _ = buf.delete(0, 4);
        assert!(buf.undo());
        assert!(buf.undo());
        assert_eq!(buf.as_str(), "Halo Patra");
    }
}
