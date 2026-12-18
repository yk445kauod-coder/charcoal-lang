use ropey::Rope;

/// A rope-backed text buffer. All positions are character offsets, so callers
/// never have to think about UTF-8 byte lengths.
#[derive(Clone, Debug, Default)]
pub struct Buffer {
    rope: Rope,
}

impl Buffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_text(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
        }
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    pub fn len_lines(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn line(&self, line: usize) -> String {
        if line >= self.len_lines() {
            return String::new();
        }
        self.rope.line(line).to_string()
    }

    pub fn line_start(&self, line: usize) -> usize {
        if line >= self.len_lines() {
            return self.len_chars();
        }
        self.rope.line_to_char(line)
    }

    pub fn line_col(&self, position: usize) -> (usize, usize) {
        let position = position.min(self.len_chars());
        let line = self.rope.char_to_line(position);
        (line, position - self.rope.line_to_char(line))
    }

    pub fn position(&self, line: usize, column: usize) -> usize {
        let start = self.line_start(line);
        let length = self.line(line).trim_end_matches('\n').chars().count();
        start + column.min(length)
    }

    pub fn insert(&mut self, position: usize, text: &str) {
        if text.is_empty() {
            return;
        }
        let position = position.min(self.len_chars());
        self.rope.insert(position, text);
    }

    pub fn insert_char(&mut self, position: usize, ch: char) {
        let position = position.min(self.len_chars());
        self.rope.insert_char(position, ch);
    }

    pub fn remove(&mut self, start: usize, end: usize) {
        let start = start.min(self.len_chars());
        let end = end.min(self.len_chars());
        if start < end {
            self.rope.remove(start..end);
        }
    }

    pub fn replace(&mut self, start: usize, end: usize, text: &str) {
        self.remove(start, end);
        self.insert(start, text);
    }

    pub fn slice(&self, start: usize, end: usize) -> String {
        let start = start.min(self.len_chars());
        let end = end.min(self.len_chars()).max(start);
        self.rope.slice(start..end).to_string()
    }
}
