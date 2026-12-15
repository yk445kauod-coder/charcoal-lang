use serde::Serialize;

pub type SourceId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Span {
    pub source: SourceId,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub id: SourceId,
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
}

impl SourceMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> SourceId {
        let id = self.files.len() as SourceId;
        self.files.push(SourceFile {
            id,
            name: name.into(),
            text: text.into(),
        });
        id
    }

    pub fn file(&self, id: SourceId) -> &SourceFile {
        &self.files[id as usize]
    }

    pub fn line_col(&self, span: Span) -> (u32, u32) {
        let file = self.file(span.source);
        let start = (span.start as usize).min(file.text.len());
        let mut line = 1;
        let mut col = 1;
        for (idx, ch) in file.text.char_indices() {
            if idx >= start {
                break;
            }
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
        }
        (line, col)
    }
}
