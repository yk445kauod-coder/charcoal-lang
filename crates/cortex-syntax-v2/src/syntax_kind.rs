use rowan::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum SyntaxKind {
    Whitespace = 0,
    Comment = 1,
    Trivia = 2,
    Ident = 3,
    Int = 4,
    Float = 5,
    Str = 6,
    Keyword = 7,
    Punct = 8,
    Newline = 9,
    Indent = 10,
    Dedent = 11,
    Eof = 12,
    Token = 13,
    SourceFile = 14,
    Statement = 15,
    Expression = 16,
    Block = 17,
    Error = 18,
}

const ALL: [SyntaxKind; 19] = [
    SyntaxKind::Whitespace,
    SyntaxKind::Comment,
    SyntaxKind::Trivia,
    SyntaxKind::Ident,
    SyntaxKind::Int,
    SyntaxKind::Float,
    SyntaxKind::Str,
    SyntaxKind::Keyword,
    SyntaxKind::Punct,
    SyntaxKind::Newline,
    SyntaxKind::Indent,
    SyntaxKind::Dedent,
    SyntaxKind::Eof,
    SyntaxKind::Token,
    SyntaxKind::SourceFile,
    SyntaxKind::Statement,
    SyntaxKind::Expression,
    SyntaxKind::Block,
    SyntaxKind::Error,
];

impl SyntaxKind {
    pub fn is_trivia(self) -> bool {
        matches!(
            self,
            SyntaxKind::Whitespace | SyntaxKind::Comment | SyntaxKind::Trivia
        )
    }

    pub fn is_token(self) -> bool {
        matches!(
            self,
            SyntaxKind::Ident
                | SyntaxKind::Int
                | SyntaxKind::Float
                | SyntaxKind::Str
                | SyntaxKind::Keyword
                | SyntaxKind::Punct
                | SyntaxKind::Newline
                | SyntaxKind::Indent
                | SyntaxKind::Dedent
                | SyntaxKind::Eof
                | SyntaxKind::Token
        )
    }
}

impl From<SyntaxKind> for rowan::SyntaxKind {
    fn from(kind: SyntaxKind) -> Self {
        rowan::SyntaxKind(kind as u16)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CortexLanguage {}

impl Language for CortexLanguage {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> Self::Kind {
        ALL.get(raw.0 as usize)
            .copied()
            .unwrap_or(SyntaxKind::Error)
    }

    fn kind_to_raw(kind: Self::Kind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type SyntaxNode = rowan::SyntaxNode<CortexLanguage>;
pub type SyntaxToken = rowan::SyntaxToken<CortexLanguage>;
