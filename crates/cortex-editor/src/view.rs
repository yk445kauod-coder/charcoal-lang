use serde::{Deserialize, Serialize};

use crate::highlight::{Highlighter, TokenClass};
use crate::{Buffer, CursorSet};

pub type Rgba = [u8; 4];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawOp {
    Rect {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color: Rgba,
    },
    Text {
        x: i32,
        y: i32,
        text: String,
        color: Rgba,
        size: u32,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub ops: Vec<DrawOp>,
}

impl Frame {
    /// Render the frame with `cortex-graphics`; returns straight RGBA pixels.
    pub fn render(&self) -> Option<(u32, u32, Vec<u8>)> {
        let mut graphics = cortex_graphics::Graphics::new(self.width, self.height)?;
        for op in &self.ops {
            match op {
                DrawOp::Rect {
                    x,
                    y,
                    width,
                    height,
                    color,
                } => {
                    graphics.fill_rect(*x as f32, *y as f32, *width as f32, *height as f32, *color)
                }
                DrawOp::Text {
                    x,
                    y,
                    text,
                    color,
                    size,
                } => {
                    graphics.text(text, *x as f32, *y as f32, *size as f32, *color);
                }
            }
        }
        Some((self.width, self.height, graphics.pixels()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub background: Rgba,
    pub foreground: Rgba,
    pub muted: Rgba,
    pub gutter: Rgba,
    pub current_line: Rgba,
    pub selection: Rgba,
    pub cursor: Rgba,
    pub keyword: Rgba,
    pub string: Rgba,
    pub number: Rgba,
    pub ident: Rgba,
    pub operator: Rgba,
    pub error: Rgba,
    pub warning: Rgba,
    pub breakpoint: Rgba,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: [12, 10, 9, 255],
            foreground: [231, 229, 228, 255],
            muted: [168, 162, 158, 255],
            gutter: [87, 83, 78, 255],
            current_line: [26, 22, 20, 255],
            selection: [59, 42, 29, 255],
            cursor: [251, 146, 60, 255],
            keyword: [251, 146, 60, 255],
            string: [52, 211, 153, 255],
            number: [125, 211, 252, 255],
            ident: [231, 229, 228, 255],
            operator: [168, 162, 158, 255],
            error: [248, 113, 113, 255],
            warning: [251, 191, 36, 255],
            breakpoint: [248, 113, 113, 255],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiagnosticMark {
    pub line: usize,
    pub severity: Severity,
}

#[derive(Clone, Debug)]
pub struct EditorView {
    pub width: u32,
    pub height: u32,
    pub line_height: f32,
    pub char_width: f32,
    pub font_size: u32,
    pub gutter_width: f32,
    pub scroll_line: usize,
    pub scroll_column: usize,
    pub wrap: bool,
    pub breakpoints: Vec<usize>,
    pub diagnostics: Vec<DiagnosticMark>,
}

impl Default for EditorView {
    fn default() -> Self {
        Self {
            width: 900,
            height: 560,
            line_height: 22.0,
            char_width: 8.0,
            font_size: 14,
            gutter_width: 52.0,
            scroll_line: 0,
            scroll_column: 0,
            wrap: false,
            breakpoints: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
struct Row<'a> {
    line: usize,
    chunk_start: usize,
    chunk: &'a str,
    y: i32,
    theme: Theme,
}

impl EditorView {
    pub fn visible_lines(&self) -> usize {
        (self.height as f32 / self.line_height).ceil() as usize
    }

    pub fn max_columns(&self) -> usize {
        (((self.width as f32 - self.gutter_width) / self.char_width).floor() as usize).max(1)
    }

    pub fn frame(
        &self,
        buffer: &Buffer,
        cursors: &CursorSet,
        highlighter: &mut Highlighter,
        theme: Theme,
    ) -> Frame {
        let mut frame = Frame {
            width: self.width,
            height: self.height,
            ops: vec![DrawOp::Rect {
                x: 0,
                y: 0,
                width: self.width as i32,
                height: self.height as i32,
                color: theme.background,
            }],
        };
        let cursor_line = buffer.line_col(cursors.primary().pos).0;
        let max_columns = self.max_columns();
        let visible = self.visible_lines();
        let mut row = if self.wrap { 0 } else { self.scroll_line };
        let start_line = if self.wrap { 0 } else { self.scroll_line };
        for line in start_line..buffer.len_lines() {
            let text = buffer.line(line).trim_end_matches('\n').to_string();
            let chunks = self.chunks(&text, max_columns);
            for (index, (chunk_start, chunk)) in chunks.iter().enumerate() {
                if row >= self.scroll_line + visible {
                    return self.finish(frame, buffer, cursors, theme);
                }
                if row >= self.scroll_line {
                    let y = ((row - self.scroll_line) as f32 * self.line_height) as i32;
                    if line == cursor_line {
                        frame.ops.push(DrawOp::Rect {
                            x: 0,
                            y,
                            width: self.width as i32,
                            height: self.line_height as i32,
                            color: theme.current_line,
                        });
                    }
                    if index == 0 {
                        frame.ops.push(DrawOp::Text {
                            x: 8,
                            y: y + 3,
                            text: (line + 1).to_string(),
                            color: theme.gutter,
                            size: self.font_size,
                        });
                        if self.breakpoints.contains(&line) {
                            frame.ops.push(DrawOp::Rect {
                                x: (self.gutter_width - 14.0) as i32,
                                y: y + 6,
                                width: 7,
                                height: 7,
                                color: theme.breakpoint,
                            });
                        }
                    }
                    let row_view = Row {
                        line,
                        chunk_start: *chunk_start,
                        chunk,
                        y,
                        theme,
                    };
                    self.selection_ops(&mut frame, buffer, cursors, row_view);
                    self.text_ops(&mut frame, buffer, highlighter, row_view);
                    if let Some(mark) = self.diagnostics.iter().find(|mark| mark.line == line) {
                        frame.ops.push(DrawOp::Rect {
                            x: self.gutter_width as i32,
                            y: y + self.line_height as i32 - 2,
                            width: (self.width as f32 - self.gutter_width) as i32,
                            height: 2,
                            color: match mark.severity {
                                Severity::Error => theme.error,
                                Severity::Warning => theme.warning,
                            },
                        });
                    }
                    self.cursor_ops(&mut frame, buffer, cursors, row_view);
                }
                row += 1;
            }
        }
        self.finish(frame, buffer, cursors, theme)
    }

    fn finish(
        &self,
        mut frame: Frame,
        buffer: &Buffer,
        cursors: &CursorSet,
        theme: Theme,
    ) -> Frame {
        // Cursors outside the rendered rows still need a frame; they are drawn
        // by `cursor_ops` while their line is visible.
        let _ = (buffer, cursors, theme);
        if frame.ops.len() == 1 {
            frame.ops.push(DrawOp::Text {
                x: self.gutter_width as i32,
                y: 3,
                text: String::new(),
                color: theme.foreground,
                size: self.font_size,
            });
        }
        frame
    }

    fn chunks(&self, text: &str, max_columns: usize) -> Vec<(usize, String)> {
        let chars: Vec<char> = text.chars().collect();
        if !self.wrap || chars.len() <= max_columns {
            return vec![(0, text.to_string())];
        }
        chars
            .chunks(max_columns)
            .enumerate()
            .map(|(index, chunk)| (index * max_columns, chunk.iter().collect()))
            .collect()
    }

    fn selection_ops(&self, frame: &mut Frame, buffer: &Buffer, cursors: &CursorSet, row: Row<'_>) {
        let Row {
            line,
            chunk_start,
            chunk,
            y,
            theme,
        } = row;
        let start = buffer.line_start(line);
        let length = chunk.chars().count();
        for cursor in cursors.cursors() {
            let Some((selection_start, selection_end)) = cursor.selection() else {
                continue;
            };
            let from = selection_start.max(start + chunk_start);
            let to = selection_end.min(start + chunk_start + length);
            if from >= to {
                continue;
            }
            let column = from - (start + chunk_start);
            let width = to - from;
            frame.ops.push(DrawOp::Rect {
                x: (self.gutter_width + column as f32 * self.char_width) as i32,
                y,
                width: (width as f32 * self.char_width) as i32,
                height: self.line_height as i32,
                color: theme.selection,
            });
        }
    }

    fn cursor_ops(&self, frame: &mut Frame, buffer: &Buffer, cursors: &CursorSet, row: Row<'_>) {
        let Row {
            line,
            chunk_start,
            chunk,
            y,
            theme,
        } = row;
        let length = chunk.chars().count();
        for cursor in cursors.cursors() {
            let (cursor_line, column) = buffer.line_col(cursor.pos);
            if cursor_line != line || column < chunk_start || column > chunk_start + length {
                continue;
            }
            let x = self.gutter_width + (column - chunk_start) as f32 * self.char_width;
            frame.ops.push(DrawOp::Rect {
                x: x as i32,
                y: y + 2,
                width: 2,
                height: self.line_height as i32 - 4,
                color: theme.cursor,
            });
        }
    }

    fn text_ops(
        &self,
        frame: &mut Frame,
        buffer: &Buffer,
        highlighter: &mut Highlighter,
        row: Row<'_>,
    ) {
        let Row {
            line,
            chunk_start,
            chunk,
            y,
            theme,
        } = row;
        if chunk.is_empty() {
            return;
        }
        let rtl = chunk
            .chars()
            .any(|ch| matches!(ch as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF));
        let spans = if rtl {
            Vec::new()
        } else {
            highlighter.line_spans(buffer, line)
        };
        if spans.is_empty() {
            frame.ops.push(DrawOp::Text {
                x: self.gutter_width as i32,
                y: y + 3,
                text: chunk.to_string(),
                color: theme.foreground,
                size: self.font_size,
            });
            return;
        }
        let chars: Vec<char> = chunk.chars().collect();
        let chunk_end = chunk_start + chars.len();
        let mut column = 0;
        for span in spans {
            if span.end <= chunk_start || span.start >= chunk_end {
                continue;
            }
            let start = span.start.max(chunk_start) - chunk_start;
            let end = span.end.min(chunk_end) - chunk_start;
            if start > column {
                let gap: String = chars[column..start.min(chars.len())].iter().collect();
                push_text(self, frame, &gap, column, y, theme.foreground);
            }
            let start = start.max(column);
            if end > start {
                let token: String = chars[start..end].iter().collect();
                push_text(
                    self,
                    frame,
                    &token,
                    start,
                    y,
                    class_color(span.class, theme),
                );
            }
            column = column.max(end);
        }
        if column < chars.len() {
            let rest: String = chars[column..].iter().collect();
            push_text(self, frame, &rest, column, y, theme.foreground);
        }
    }
}

fn push_text(view: &EditorView, frame: &mut Frame, text: &str, column: usize, y: i32, color: Rgba) {
    let x = view.gutter_width + column as f32 * view.char_width;
    frame.ops.push(DrawOp::Text {
        x: x as i32,
        y: y + 3,
        text: text.to_string(),
        color,
        size: view.font_size,
    });
}

fn class_color(class: TokenClass, theme: Theme) -> Rgba {
    match class {
        TokenClass::Keyword => theme.keyword,
        TokenClass::String => theme.string,
        TokenClass::Number => theme.number,
        TokenClass::Ident => theme.ident,
        TokenClass::Operator => theme.operator,
        TokenClass::Punctuation => theme.muted,
    }
}
