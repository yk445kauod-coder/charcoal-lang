use rowan::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum SyntaxKind {
    Trivia = 0,
    Token = 1,
    Statement = 2,
    SourceFile = 3,
    Error = 4,
    Expression = 5,
    Block = 6,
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
        match raw.0 {
            0 => SyntaxKind::Trivia,
            1 => SyntaxKind::Token,
            2 => SyntaxKind::Statement,
            3 => SyntaxKind::SourceFile,
            4 => SyntaxKind::Error,
            5 => SyntaxKind::Expression,
            6 => SyntaxKind::Block,
            _ => SyntaxKind::Error,
        }
    }

    fn kind_to_raw(kind: Self::Kind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type SyntaxNode = rowan::SyntaxNode<CortexLanguage>;
pub type SyntaxToken = rowan::SyntaxToken<CortexLanguage>;
