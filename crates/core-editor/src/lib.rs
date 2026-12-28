use patra_core_buffer::TextBuffer;

pub const MAX_CURSORS: usize = 10_000;
pub const VIRTUAL_SCROLL_WINDOW: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub line: usize,
    pub column: usize,
    pub anchor: Option<(usize, usize)>,
}

#[derive(Debug, Clone)]
pub struct EditorState {
    pub buffer: TextBuffer,
    pub cursors: Vec<Cursor>,
    pub scroll_line: usize,
    pub zen_mode: bool,
    pub language_id: String,
    pub encoding: String,
}

impl EditorState {
    pub fn new(initial: impl Into<String>, language_id: impl Into<String>) -> Self {
        Self {
            buffer: TextBuffer::new(initial),
            cursors: vec![Cursor {
                line: 1,
                column: 1,
                anchor: None,
            }],
            scroll_line: 0,
            zen_mode: false,
            language_id: language_id.into(),
            encoding: "UTF-8".to_string(),
        }
    }

    pub fn add_cursor(&mut self, line: usize, column: usize) -> bool {
        if self.cursors.len() >= MAX_CURSORS {
            return false;
        }
        self.cursors.push(Cursor {
            line,
            column,
            anchor: None,
        });
        true
    }

    pub fn primary_cursor(&self) -> Cursor {
        self.cursors.first().copied().unwrap_or(Cursor {
            line: 1,
            column: 1,
            anchor: None,
        })
    }

    pub fn visible_viewport(&self) -> Vec<&str> {
        self.buffer
            .visible_lines(self.scroll_line, VIRTUAL_SCROLL_WINDOW)
    }

    pub fn toggle_zen_mode(&mut self) {
        self.zen_mode = !self.zen_mode;
    }
}
