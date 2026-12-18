use serde::{Deserialize, Serialize};
use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation;

use crate::Buffer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub pos: usize,
    pub anchor: Option<usize>,
}

impl Cursor {
    pub fn new(pos: usize) -> Self {
        Self { pos, anchor: None }
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if anchor == self.pos {
            return None;
        }
        Some((anchor.min(self.pos), anchor.max(self.pos)))
    }

    fn move_to(&mut self, position: usize, extend: bool) {
        if extend {
            self.anchor.get_or_insert(self.pos);
        } else {
            self.anchor = None;
        }
        self.pos = position;
    }
}

#[derive(Clone, Debug, Default)]
pub struct CursorSet {
    cursors: Vec<Cursor>,
    primary: usize,
}

impl CursorSet {
    pub fn new(position: usize) -> Self {
        Self {
            cursors: vec![Cursor::new(position)],
            primary: 0,
        }
    }

    pub fn cursors(&self) -> &[Cursor] {
        &self.cursors
    }

    pub fn primary(&self) -> &Cursor {
        &self.cursors[self.primary]
    }

    pub fn primary_mut(&mut self) -> &mut Cursor {
        &mut self.cursors[self.primary]
    }

    pub fn add(&mut self, cursor: Cursor) {
        self.cursors.push(cursor);
        self.normalize();
    }

    pub fn clear_secondary(&mut self) {
        let primary = self.cursors[self.primary];
        self.cursors.clear();
        self.cursors.push(primary);
        self.primary = 0;
    }

    pub fn move_logical(&mut self, buffer: &Buffer, left: bool, extend: bool) {
        for cursor in &mut self.cursors {
            let position = if left {
                prev_grapheme(buffer, cursor.pos)
            } else {
                next_grapheme(buffer, cursor.pos)
            };
            cursor.move_to(position, extend);
        }
        self.normalize();
    }

    pub fn move_visual(&mut self, buffer: &Buffer, left: bool, extend: bool) {
        for cursor in &mut self.cursors {
            let position = visual_neighbor(buffer, cursor.pos, left);
            cursor.move_to(position, extend);
        }
        self.normalize();
    }

    pub fn move_word(&mut self, buffer: &Buffer, left: bool, extend: bool) {
        for cursor in &mut self.cursors {
            let position = word_neighbor(buffer, cursor.pos, left);
            cursor.move_to(position, extend);
        }
        self.normalize();
    }

    pub fn home(&mut self, buffer: &Buffer, extend: bool) {
        for cursor in &mut self.cursors {
            let (line, _) = buffer.line_col(cursor.pos);
            let position = buffer.line_start(line);
            cursor.move_to(position, extend);
        }
        self.normalize();
    }

    pub fn end(&mut self, buffer: &Buffer, extend: bool) {
        for cursor in &mut self.cursors {
            let (line, _) = buffer.line_col(cursor.pos);
            let text = buffer.line(line);
            let length = text.trim_end_matches('\n').chars().count();
            let position = buffer.line_start(line) + length;
            cursor.move_to(position, extend);
        }
        self.normalize();
    }

    pub fn select_all_occurrences(&mut self, buffer: &Buffer) {
        let Some((start, end)) = self.primary().selection() else {
            return;
        };
        let needle = buffer.slice(start, end);
        if needle.is_empty() {
            return;
        }
        let haystack = buffer.text();
        let mut cursors = Vec::new();
        let mut offset = 0;
        while let Some(found) = haystack[offset..].find(&needle) {
            let byte = offset + found;
            let start = haystack[..byte].chars().count();
            let end = start + needle.chars().count();
            cursors.push(Cursor {
                pos: end,
                anchor: Some(start),
            });
            offset = byte + needle.len();
        }
        if !cursors.is_empty() {
            self.cursors = cursors;
            self.primary = 0;
        }
    }

    pub fn add_next_occurrence(&mut self, buffer: &Buffer) {
        let Some((start, end)) = self.primary().selection() else {
            return;
        };
        let needle = buffer.slice(start, end);
        if needle.is_empty() {
            return;
        }
        let haystack = buffer.text();
        let from = buffer
            .text()
            .char_indices()
            .nth(end)
            .map_or(haystack.len(), |(byte, _)| byte);
        if let Some(found) = haystack[from..].find(&needle) {
            let byte = from + found;
            let start = haystack[..byte].chars().count();
            let end = start + needle.chars().count();
            self.cursors.push(Cursor {
                pos: end,
                anchor: Some(start),
            });
            self.primary = self.cursors.len() - 1;
            self.normalize();
        }
    }

    pub fn normalize(&mut self) {
        if self.cursors.is_empty() {
            self.cursors.push(Cursor::new(0));
            self.primary = 0;
            return;
        }
        let primary = self.cursors[self.primary];
        self.cursors.sort_by_key(|cursor| cursor.pos);
        self.cursors.dedup_by_key(|cursor| cursor.pos);
        self.primary = self
            .cursors
            .iter()
            .position(|cursor| *cursor == primary)
            .unwrap_or(0);
    }
}

fn line_bounds(buffer: &Buffer, position: usize) -> (usize, String) {
    let (line, _) = buffer.line_col(position);
    let text = buffer.line(line).trim_end_matches('\n').to_string();
    (line, text)
}

fn prev_grapheme(buffer: &Buffer, position: usize) -> usize {
    let (line, text) = line_bounds(buffer, position);
    let column = position - buffer.line_start(line);
    if column == 0 {
        if line == 0 {
            return 0;
        }
        let previous = buffer.line(line - 1);
        return buffer.line_start(line - 1) + previous.trim_end_matches('\n').chars().count();
    }
    let byte = text
        .char_indices()
        .nth(column)
        .map_or(text.len(), |(byte, _)| byte);
    let start = text[..byte]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(byte, _)| byte);
    buffer.line_start(line) + text[..start].chars().count()
}

fn next_grapheme(buffer: &Buffer, position: usize) -> usize {
    let (line, text) = line_bounds(buffer, position);
    let column = position - buffer.line_start(line);
    if column >= text.chars().count() {
        if line + 1 >= buffer.len_lines() {
            return buffer.len_chars();
        }
        return buffer.line_start(line + 1);
    }
    let byte = text
        .char_indices()
        .nth(column)
        .map_or(text.len(), |(byte, _)| byte);
    let end = text[byte..]
        .graphemes(true)
        .next()
        .map_or(byte, |grapheme| byte + grapheme.len());
    buffer.line_start(line) + text[..end].chars().count()
}

fn visual_neighbor(buffer: &Buffer, position: usize, left: bool) -> usize {
    let (line, text) = line_bounds(buffer, position);
    if text.is_empty() {
        return if left {
            prev_grapheme(buffer, position)
        } else {
            next_grapheme(buffer, position)
        };
    }
    let column = position - buffer.line_start(line);
    let byte = text
        .char_indices()
        .nth(column)
        .map_or(text.len(), |(byte, _)| byte);
    let bidi = BidiInfo::new(&text, None);
    let level = bidi
        .levels
        .get(byte)
        .copied()
        .unwrap_or(unicode_bidi::Level::ltr());
    let rtl = level.number() % 2 == 1;
    let move_back = (left && !rtl) || (!left && rtl);
    if move_back {
        prev_grapheme(buffer, position)
    } else {
        next_grapheme(buffer, position)
    }
}

fn word_neighbor(buffer: &Buffer, position: usize, left: bool) -> usize {
    let text = buffer.text();
    let chars: Vec<char> = text.chars().collect();
    let mut index = position.min(chars.len());
    let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
    if left {
        while index > 0 && !is_word(chars[index - 1]) {
            index -= 1;
        }
        while index > 0 && is_word(chars[index - 1]) {
            index -= 1;
        }
    } else {
        while index < chars.len() && !is_word(chars[index]) {
            index += 1;
        }
        while index < chars.len() && is_word(chars[index]) {
            index += 1;
        }
    }
    index
}
