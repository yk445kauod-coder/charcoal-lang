//! Typed views over the lossless rowan tree.
//!
//! These wrappers do not own syntax data; they borrow a `SyntaxNode` and add
//! navigation helpers. The underlying tree remains the source of truth.

use crate::{SyntaxKind, SyntaxNode, SyntaxToken};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    syntax: SyntaxNode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    syntax: SyntaxNode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expression {
    syntax: SyntaxNode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    syntax: SyntaxNode,
}

macro_rules! ast_node {
    ($name:ident, $kind:ident) => {
        impl $name {
            pub fn cast(node: SyntaxNode) -> Option<Self> {
                (node.kind() == SyntaxKind::$kind).then_some(Self { syntax: node })
            }

            pub fn syntax(&self) -> &SyntaxNode {
                &self.syntax
            }

            pub fn text(&self) -> String {
                self.syntax.text().to_string()
            }

            pub fn range(&self) -> rowan::TextRange {
                self.syntax.text_range()
            }
        }
    };
}

ast_node!(SourceFile, SourceFile);
ast_node!(Statement, Statement);
ast_node!(Expression, Expression);
ast_node!(Block, Block);

impl SourceFile {
    pub fn statements(&self) -> impl Iterator<Item = Statement> + '_ {
        self.syntax.children().filter_map(Statement::cast)
    }

    pub fn tokens(&self) -> impl Iterator<Item = SyntaxToken> + '_ {
        self.syntax
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
    }
}

impl Statement {
    pub fn expressions(&self) -> impl Iterator<Item = Expression> + '_ {
        self.syntax.descendants().filter_map(Expression::cast)
    }

    pub fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        self.syntax.descendants().filter_map(Block::cast)
    }
}

impl Expression {
    pub fn tokens(&self) -> impl Iterator<Item = SyntaxToken> + '_ {
        self.syntax
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
    }
}

impl Block {
    pub fn statements(&self) -> impl Iterator<Item = Statement> + '_ {
        self.syntax.children().filter_map(Statement::cast)
    }
}
