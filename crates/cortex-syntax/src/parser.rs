use crate::ast::{
    BinaryOp, Block, Expr, MatchPattern, Program, Stmt, UnaryOp, drop_expr_iterative,
    drop_stmt_iterative, expr_depth, stmt_depth,
};
use crate::diagnostic::Diagnostic;
use crate::lexer::lex;
use crate::source::{SourceId, Span};
use crate::token::{FStrPart, Keyword, Op, Token, TokenKind};

#[derive(Clone, Debug)]
pub struct ParseOutput {
    pub program: Program,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn parse(mut tokens: Vec<Token>, source_id: SourceId) -> ParseOutput {
    if tokens.is_empty() {
        tokens.push(Token::new(
            TokenKind::Eof,
            Span {
                source: source_id,
                start: 0,
                end: 0,
            },
        ));
    }
    let mut parser = Parser {
        tokens,
        pos: 0,
        source_id,
        diagnostics: Vec::new(),
        depth: 0,
    };
    let program = parser.parse_program();
    ParseOutput {
        program,
        diagnostics: parser.diagnostics,
    }
}

pub fn parse_expression_fragment(source: &str, source_id: SourceId) -> (Expr, Vec<Diagnostic>) {
    let lexed = lex(source, source_id);
    let mut parser = Parser {
        tokens: lexed.tokens,
        pos: 0,
        source_id,
        diagnostics: lexed.diagnostics,
        depth: 0,
    };
    let expr = parser.parse_expression();
    if expr_depth(&expr) > MAX_STMT_DEPTH {
        let span = parser.previous_span();
        drop_expr_iterative(expr);
        parser.diagnostics.push(Diagnostic::error(
            "CTX002",
            "expression chain is too long",
            "سلسلة التعبير طويلة جدًا",
            span,
        ));
        return (Expr::Null, parser.diagnostics);
    }
    (expr, parser.diagnostics)
}

const MAX_EXPR_DEPTH: usize = 64;
const MAX_STMT_DEPTH: usize = 20_000;

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    source_id: SourceId,
    diagnostics: Vec<Diagnostic>,
    depth: usize,
}

impl Parser {
    fn parse_program(&mut self) -> Program {
        let mut statements = Vec::new();
        while !self.at_eof() {
            if matches!(
                self.peek().kind,
                TokenKind::Newline | TokenKind::Dedent | TokenKind::Op(Op::Semicolon)
            ) {
                self.advance();
                continue;
            }
            let before = self.pos;
            let errors = self.diagnostics.len();
            if let Some(stmt) = self.parse_statement() {
                statements.push(stmt);
            }
            if self.diagnostics.len() > errors {
                self.synchronize();
            }
            if self.pos == before {
                self.advance();
            }
        }
        Program { statements }
    }

    fn parse_statement(&mut self) -> Option<Stmt> {
        let stmt = self.parse_statement_inner()?;
        if stmt_depth(&stmt) > MAX_STMT_DEPTH {
            let span = self.previous_span();
            drop_stmt_iterative(stmt);
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "expression chain is too long",
                "سلسلة التعبير طويلة جدًا",
                span,
            ));
            return Some(Stmt::Pass { span });
        }
        Some(stmt)
    }

    fn parse_statement_inner(&mut self) -> Option<Stmt> {
        if self.eat_op(Op::At) {
            let start = self.previous_span().start;
            let decorator = self.parse_expression();
            self.skip_newlines();
            let target = self.parse_statement()?;
            return Some(Stmt::Decorated {
                decorator,
                target: Box::new(target),
                span: self.span_from(start),
            });
        }
        if self.eat_kw(Keyword::Show) {
            let start = self.previous_span().start;
            let value = self.parse_expression();
            return Some(Stmt::Show {
                value,
                span: self.span_from(start),
            });
        }
        if self.eat_kw(Keyword::If) {
            return Some(self.parse_if());
        }
        if self.eat_kw(Keyword::Try) {
            return Some(self.parse_try());
        }
        if self.eat_kw(Keyword::Match) {
            return Some(self.parse_match());
        }
        if self.eat_kw(Keyword::Throw) {
            let start = self.previous_span().start;
            let mut value = self.parse_expression();
            if self.eat_kw(Keyword::From) {
                let cause = self.parse_expression();
                let span = self.span_from(start);
                value = Expr::Call {
                    callee: Box::new(Expr::Ident("_raise_from".to_string())),
                    args: vec![value, cause],
                    span,
                };
            }
            return Some(Stmt::Throw {
                value,
                span: self.span_from(start),
            });
        }
        if self.eat_kw(Keyword::Repeat) {
            let start = self.previous_span().start;
            let count = self.parse_expression();
            self.eat_kw(Keyword::Times);
            let body = self.parse_block();
            return Some(Stmt::Repeat {
                count,
                body,
                span: self.span_from(start),
            });
        }
        if self.eat_kw(Keyword::Loop) {
            let start = self.previous_span().start;
            let body = self.parse_block();
            return Some(Stmt::While {
                condition: Expr::Bool(true),
                body,
                span: self.span_from(start),
            });
        }
        if self.eat_kw(Keyword::While) {
            let start = self.previous_span().start;
            let condition = self.parse_expression();
            self.eat_kw(Keyword::Then);
            let body = self.parse_block();
            return Some(Stmt::While {
                condition,
                body,
                span: self.span_from(start),
            });
        }
        if self.eat_kw(Keyword::For) {
            let start = self.previous_span().start;
            self.eat_kw(Keyword::Each);
            let name = self.expect_ident("expected loop variable")?;
            let iterable = if self.eat_kw(Keyword::From) {
                let first = self.parse_expression();
                self.expect_kw(Keyword::To, "expected 'to'");
                let last = self.parse_expression();
                Expr::Call {
                    callee: Box::new(Expr::Ident("range_inclusive".to_string())),
                    args: vec![first, last],
                    span: self.span_from(start),
                }
            } else {
                self.expect_kw(Keyword::In, "expected 'in' or 'from'");
                self.parse_expression()
            };
            let body = self.parse_block();
            return Some(Stmt::For {
                name,
                iterable,
                body,
                span: self.span_from(start),
            });
        }
        if matches!(
            self.peek().kind,
            TokenKind::Keyword(Keyword::Set | Keyword::Let)
        ) {
            let start = self.peek().span.start;
            self.advance();
            let reserved = match self.peek().kind.clone() {
                TokenKind::Keyword(keyword) if !Self::is_soft_keyword(keyword) => {
                    let span = self.peek().span;
                    self.advance();
                    self.diagnostics.push(Diagnostic::error(
                        "CTX002",
                        format!(
                            "'{}' is a reserved word and cannot be used as an assignment target",
                            keyword.as_str()
                        ),
                        format!(
                            "'{}' كلمة محجوزة ولا يمكن استخدامها كهدف إسناد",
                            keyword.as_str()
                        ),
                        span,
                    ));
                    true
                }
                _ => false,
            };
            let target = if reserved {
                Expr::Null
            } else {
                self.parse_expression()
            };
            if !reserved
                && !matches!(
                    target,
                    Expr::Ident(_) | Expr::Index { .. } | Expr::Member { .. }
                )
            {
                let span = self.previous_span();
                self.diagnostics.push(Diagnostic::error(
                    "CTX002",
                    "invalid assignment target",
                    "هدف إسناد غير صالح",
                    span,
                ));
            }
            let mut targets = vec![target.clone()];
            while self.eat_op(Op::Comma) {
                targets.push(self.parse_expression());
            }
            if targets.len() > 1 {
                for target in &targets {
                    if !matches!(
                        target,
                        Expr::Ident(_) | Expr::Index { .. } | Expr::Member { .. }
                    ) {
                        self.diagnostics.push(Diagnostic::error(
                            "CTX002",
                            "invalid assignment target",
                            "هدف إسناد غير صالح",
                            self.previous_span(),
                        ));
                    }
                }
                if !self.eat_kw(Keyword::To) && !self.eat_kw(Keyword::Be) {
                    self.expect_op(Op::Assign, "expected 'to' or '='");
                }
                let value = self.parse_expression();
                return Some(Stmt::Unpack {
                    targets,
                    value,
                    span: self.span_from(start),
                });
            }
            if let Some(op) = self.eat_compound_assign() {
                let right = self.parse_expression();
                let span = self.span_from(start);
                let value = Expr::Binary {
                    op,
                    left: Box::new(target.clone()),
                    right: Box::new(right),
                    span,
                };
                return Some(Stmt::Assign {
                    target,
                    value,
                    span,
                });
            }
            if !self.eat_kw(Keyword::To) && !self.eat_kw(Keyword::Be) {
                self.eat_op(Op::Assign);
            }
            let value = self.parse_expression();
            return Some(Stmt::Assign {
                target,
                value,
                span: self.span_from(start),
            });
        }
        if self.eat_func_keyword() {
            return Some(self.parse_func(false));
        }
        if self.eat_kw(Keyword::Class) {
            return Some(self.parse_class());
        }
        if self.eat_kw(Keyword::Async) {
            let start = self.previous_span().start;
            self.expect_func_keyword("expected 'func' after 'async'");
            let mut stmt = self.parse_func(true);
            if let Stmt::Func { span, .. } = &mut stmt {
                span.start = start;
            }
            return Some(stmt);
        }
        if self.eat_kw(Keyword::Return) {
            let start = self.previous_span().start;
            let value = if self.at_statement_end() {
                None
            } else {
                Some(self.parse_expression())
            };
            return Some(Stmt::Return {
                value,
                span: self.span_from(start),
            });
        }
        if self.eat_kw(Keyword::Break) {
            let span = self.previous_span();
            return Some(Stmt::Break { span });
        }
        if self.eat_kw(Keyword::Continue) {
            let span = self.previous_span();
            return Some(Stmt::Continue { span });
        }
        if self.eat_kw(Keyword::Pass) {
            let span = self.previous_span();
            return Some(Stmt::Pass { span });
        }
        if self.eat_kw(Keyword::Input) {
            let start = self.previous_span().start;
            let name = self.expect_ident("expected a name after input")?;
            return Some(Stmt::Input {
                name,
                span: self.span_from(start),
            });
        }
        let start = self.peek().span.start;
        let expr = self.parse_expression();
        if let Some(op) = self.eat_compound_assign() {
            if matches!(
                expr,
                Expr::Ident(_) | Expr::Index { .. } | Expr::Member { .. }
            ) {
                let right = self.parse_expression();
                let span = self.span_from(start);
                let value = Expr::Binary {
                    op,
                    left: Box::new(expr.clone()),
                    right: Box::new(right),
                    span,
                };
                return Some(Stmt::Assign {
                    target: expr,
                    value,
                    span,
                });
            }
            let span = self.previous_span();
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "invalid assignment target",
                "هدف إسناد غير صالح",
                span,
            ));
        }
        if self.eat_op(Op::Comma) {
            let mut targets = vec![expr];
            loop {
                targets.push(self.parse_expression());
                if !self.eat_op(Op::Comma) {
                    break;
                }
            }
            for target in &targets {
                if !matches!(
                    target,
                    Expr::Ident(_) | Expr::Index { .. } | Expr::Member { .. }
                ) {
                    self.diagnostics.push(Diagnostic::error(
                        "CTX002",
                        "invalid assignment target",
                        "هدف إسناد غير صالح",
                        self.previous_span(),
                    ));
                }
            }
            self.expect_op(Op::Assign, "expected '='");
            let value = self.parse_expression();
            return Some(Stmt::Unpack {
                targets,
                value,
                span: self.span_from(start),
            });
        }
        if self.eat_op(Op::Assign) {
            if matches!(
                expr,
                Expr::Ident(_) | Expr::Index { .. } | Expr::Member { .. }
            ) {
                let value = self.parse_expression();
                return Some(Stmt::Assign {
                    target: expr,
                    value,
                    span: self.span_from(start),
                });
            }
            let span = self.previous_span();
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "invalid assignment target",
                "هدف إسناد غير صالح",
                span,
            ));
        }
        Some(Stmt::Expr {
            expr,
            span: self.span_from(start),
        })
    }

    fn parse_try(&mut self) -> Stmt {
        let start = self.previous_span().start;
        let body = self.parse_block();
        self.skip_newlines();
        let had_catch = self.eat_kw(Keyword::Catch);
        let (catch_name, catch_body) = if had_catch {
            let name = match self.peek().kind.clone() {
                TokenKind::Ident(name) => {
                    self.advance();
                    Some(name)
                }
                _ => None,
            };
            (name, self.parse_block())
        } else {
            (
                None,
                Block {
                    statements: Vec::new(),
                },
            )
        };
        self.skip_newlines();
        let else_body = if had_catch && self.eat_kw(Keyword::Else) {
            self.skip_newlines();
            Some(self.parse_block())
        } else {
            None
        };
        self.skip_newlines();
        let finally_body = if self.eat_kw(Keyword::Finally) {
            Some(self.parse_block())
        } else {
            None
        };
        if !had_catch && finally_body.is_none() {
            let span = self.peek().span;
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "expected 'catch' or 'finally' after try block",
                "متوقع catch أو finally بعد كتلة try",
                span,
            ));
        }
        Stmt::Try {
            body,
            catch_name,
            catch_body,
            has_catch: had_catch,
            else_body,
            finally_body,
            span: self.span_from(start),
        }
    }

    fn parse_match(&mut self) -> Stmt {
        let start = self.previous_span().start;
        let subject = self.parse_expression();
        let mut arms = Vec::new();
        let mut else_body = None;
        if self.eat_op(Op::LBrace) {
            self.skip_layout();
            while !matches!(self.peek().kind, TokenKind::Op(Op::RBrace) | TokenKind::Eof) {
                let before = self.pos;
                if self.eat_kw(Keyword::Else) || self.eat_ident_named("_") {
                    else_body = Some(self.parse_block());
                    self.skip_layout();
                    break;
                }
                if let Some(pattern) = self.parse_match_pattern() {
                    self.expect_op(Op::Colon, "expected ':' after match pattern");
                    arms.push((pattern, self.parse_block()));
                } else {
                    self.synchronize();
                }
                self.skip_layout();
                if self.pos == before {
                    self.advance();
                }
            }
            if !self.eat_op(Op::RBrace) {
                let span = self.peek().span;
                self.diagnostics.push(Diagnostic::error(
                    "CTX002",
                    "expected '}'",
                    "متوقع '}'",
                    span,
                ));
            }
        } else {
            self.expect_op(Op::Colon, "expected '{' or ':' after match value");
            if self.eat_kind(TokenKind::Newline) {
                if !self.eat_kind(TokenKind::Indent) {
                    let span = self.peek().span;
                    self.diagnostics.push(Diagnostic::error(
                        "CTX002",
                        "expected an indented match block",
                        "متوقع كتلة match مُزاحة",
                        span,
                    ));
                }
                while !matches!(
                    self.peek().kind,
                    TokenKind::Dedent | TokenKind::Op(Op::RBrace) | TokenKind::Eof
                ) {
                    let before = self.pos;
                    self.skip_newlines();
                    if matches!(
                        self.peek().kind,
                        TokenKind::Dedent | TokenKind::Op(Op::RBrace) | TokenKind::Eof
                    ) {
                        break;
                    }
                    if self.eat_kw(Keyword::Else) || self.eat_ident_named("_") {
                        else_body = Some(self.parse_block());
                        self.skip_newlines();
                        break;
                    }
                    if let Some(pattern) = self.parse_match_pattern() {
                        self.expect_op(Op::Colon, "expected ':' after match pattern");
                        arms.push((pattern, self.parse_block()));
                    } else {
                        self.synchronize();
                    }
                    if self.pos == before {
                        self.advance();
                    }
                }
                self.eat_kind(TokenKind::Dedent);
            } else {
                let span = self.peek().span;
                self.diagnostics.push(Diagnostic::error(
                    "CTX002",
                    "expected an indented match block",
                    "متوقع كتلة match مُزاحة",
                    span,
                ));
            }
        }
        Stmt::Match {
            subject,
            arms,
            else_body,
            span: self.span_from(start),
        }
    }

    fn parse_match_pattern(&mut self) -> Option<MatchPattern> {
        let negative = self.eat_op(Op::Minus);
        let pattern = match self.peek().kind.clone() {
            TokenKind::Int(value) if !negative => MatchPattern::Int(value),
            TokenKind::Int(value) => MatchPattern::Int(-value),
            TokenKind::MinMagnitude if negative => MatchPattern::Int(i64::MIN),
            TokenKind::Float(value) if !negative => MatchPattern::Float(value),
            TokenKind::Float(value) => MatchPattern::Float(-value),
            TokenKind::Str(value) if !negative => MatchPattern::Str(value),
            TokenKind::Keyword(Keyword::True) if !negative => MatchPattern::Bool(true),
            TokenKind::Keyword(Keyword::False) if !negative => MatchPattern::Bool(false),
            TokenKind::Keyword(Keyword::Null) if !negative => MatchPattern::Null,
            TokenKind::Op(Op::LBracket) if !negative => {
                self.advance();
                MatchPattern::Value(Box::new(self.parse_list()))
            }
            TokenKind::Op(Op::LBrace) if !negative => {
                self.advance();
                MatchPattern::Value(Box::new(self.parse_dict()))
            }
            _ => {
                let span = self.peek().span;
                self.diagnostics.push(Diagnostic::error(
                    "CTX002",
                    "expected a literal match pattern or else",
                    "متوقع قيمة ثابتة أو else في match",
                    span,
                ));
                return None;
            }
        };
        if !matches!(pattern, MatchPattern::Value(_)) {
            self.advance();
        }
        Some(pattern)
    }

    fn parse_if(&mut self) -> Stmt {
        let start = self.previous_span().start;
        let condition = self.parse_expression();
        self.eat_kw(Keyword::Then);
        let body = self.parse_block();
        let mut branches = vec![(condition, body)];
        let mut else_body = None;
        loop {
            self.skip_newlines();
            if self.eat_kw(Keyword::Elif) {
                let condition = self.parse_expression();
                self.eat_kw(Keyword::Then);
                branches.push((condition, self.parse_block()));
                continue;
            }
            if self.eat_kw(Keyword::Else) {
                if self.eat_kw(Keyword::If) {
                    let condition = self.parse_expression();
                    self.eat_kw(Keyword::Then);
                    branches.push((condition, self.parse_block()));
                    continue;
                }
                else_body = Some(self.parse_block());
            }
            break;
        }
        Stmt::If {
            branches,
            else_body,
            span: self.span_from(start),
        }
    }

    fn parse_class(&mut self) -> Stmt {
        let start = self.previous_span().start;
        let name = self.expect_ident("expected class name").unwrap_or_default();
        let base = if self.eat_kw(Keyword::Inherit) {
            self.expect_ident("expected base class name")
        } else {
            None
        };
        let body = self.parse_block();
        Stmt::Class {
            name,
            base,
            body,
            span: self.span_from(start),
        }
    }

    fn parse_func(&mut self, is_async: bool) -> Stmt {
        let start = self.previous_span().start;
        let name = match self.expect_function_name() {
            Some(name) => name,
            None => {
                return Stmt::Expr {
                    expr: Expr::Null,
                    span: self.span_from(start),
                };
            }
        };
        let mut params = Vec::new();
        let mut defaults = Vec::new();
        if self.eat_op(Op::LParen) {
            self.skip_layout();
            if !self.check_op(Op::RParen) {
                loop {
                    let variadic = self.eat_op(Op::Star);
                    let Some(param) = self.expect_ident("expected parameter") else {
                        break;
                    };
                    if variadic {
                        params.push(format!("*{param}"));
                        defaults.push(None);
                        self.skip_layout();
                        break;
                    }
                    params.push(param);
                    defaults.push(if self.eat_op(Op::Assign) {
                        Some(self.parse_expression())
                    } else {
                        None
                    });
                    self.skip_layout();
                    if !self.eat_op(Op::Comma) {
                        break;
                    }
                    self.skip_layout();
                    if self.check_op(Op::RParen) {
                        break;
                    }
                }
            }
            self.skip_layout();
            self.expect_op(Op::RParen, "expected ')' after parameters");
        } else {
            while matches!(self.peek().kind, TokenKind::Ident(_))
                || matches!(self.peek().kind, TokenKind::Keyword(keyword) if Self::is_soft_keyword(keyword) || keyword == Keyword::Input)
                || self.check_op(Op::Star)
            {
                let variadic = self.eat_op(Op::Star);
                let param = match self.peek().kind.clone() {
                    TokenKind::Ident(_) => self.expect_ident("expected parameter"),
                    TokenKind::Keyword(Keyword::Input) => {
                        self.advance();
                        Some("input".to_string())
                    }
                    TokenKind::Keyword(keyword) => {
                        self.advance();
                        Some(keyword.as_str().to_string())
                    }
                    _ => None,
                };
                if let Some(param) = param {
                    if variadic {
                        params.push(format!("*{param}"));
                        defaults.push(None);
                        break;
                    }
                    params.push(param);
                    defaults.push(if self.eat_op(Op::Assign) {
                        Some(self.parse_expression())
                    } else {
                        None
                    });
                }
            }
        }
        if matches!(self.peek().kind, TokenKind::Keyword(_)) {
            let span = self.peek().span;
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "reserved word cannot be a parameter name",
                "لا يمكن استخدام كلمة محجوزة كاسم معامل",
                span,
            ));
            self.advance();
        }
        let body = self.parse_block();
        Stmt::Func {
            name,
            params,
            defaults,
            body,
            is_async,
            span: self.span_from(start),
        }
    }

    fn parse_block(&mut self) -> Block {
        if self.eat_op(Op::LBrace) {
            return self.parse_brace_block();
        }
        self.eat_op(Op::Colon);
        self.parse_indented_block()
    }

    fn parse_indented_block(&mut self) -> Block {
        if self.eat_kind(TokenKind::Newline) {
            if !self.eat_kind(TokenKind::Indent) {
                let span = self.peek().span;
                self.diagnostics.push(Diagnostic::error(
                    "CTX002",
                    "expected an indented block",
                    "متوقع كتلة مُزاحة",
                    span,
                ));
            }
            let mut statements = Vec::new();
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                if matches!(
                    self.peek().kind,
                    TokenKind::Newline | TokenKind::Op(Op::Semicolon)
                ) {
                    self.advance();
                    continue;
                }
                let before = self.pos;
                let errors = self.diagnostics.len();
                if let Some(stmt) = self.parse_statement() {
                    statements.push(stmt);
                }
                if self.diagnostics.len() > errors {
                    self.synchronize();
                }
                if self.pos == before {
                    self.advance();
                }
            }
            self.eat_kind(TokenKind::Dedent);
            Block { statements }
        } else {
            let stmt = self.parse_statement();
            Block {
                statements: stmt.into_iter().collect(),
            }
        }
    }

    fn parse_brace_block(&mut self) -> Block {
        let mut statements = Vec::new();
        self.skip_layout();
        while !matches!(self.peek().kind, TokenKind::Op(Op::RBrace) | TokenKind::Eof) {
            let before = self.pos;
            let errors = self.diagnostics.len();
            if let Some(stmt) = self.parse_statement() {
                statements.push(stmt);
            }
            if self.diagnostics.len() > errors {
                self.synchronize();
            }
            if self.pos == before {
                self.advance();
            }
            self.skip_layout();
        }
        if !self.eat_op(Op::RBrace) {
            let span = self.peek().span;
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "expected '}'",
                "متوقع '}'",
                span,
            ));
        }
        Block { statements }
    }

    fn skip_newlines(&mut self) {
        while self.eat_kind(TokenKind::Newline) {}
    }

    fn skip_layout(&mut self) {
        while matches!(
            self.peek().kind,
            TokenKind::Newline
                | TokenKind::Indent
                | TokenKind::Dedent
                | TokenKind::Op(Op::Semicolon)
        ) {
            self.advance();
        }
    }

    fn synchronize(&mut self) {
        while !matches!(
            self.peek().kind,
            TokenKind::Newline
                | TokenKind::Dedent
                | TokenKind::Op(Op::RBrace)
                | TokenKind::Op(Op::Semicolon)
                | TokenKind::Eof
        ) {
            self.advance();
        }
        if matches!(
            self.peek().kind,
            TokenKind::Newline | TokenKind::Op(Op::Semicolon)
        ) {
            self.advance();
        }
    }

    fn at_statement_end(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::Newline
                | TokenKind::Dedent
                | TokenKind::Op(Op::RBrace)
                | TokenKind::Op(Op::Semicolon)
                | TokenKind::Eof
        )
    }

    fn parse_expression(&mut self) -> Expr {
        let start = self.peek().span.start;
        if self.depth >= MAX_EXPR_DEPTH {
            let span = self.peek().span;
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "expression nesting is too deep",
                "تعشيش التعبير عميق جدًا",
                span,
            ));
            if !self.at_eof() {
                self.advance();
            }
            return Expr::Null;
        }
        self.depth += 1;
        let mut expr = self.parse_logic();
        if self.eat_kw(Keyword::If) {
            let condition = self.parse_logic();
            self.expect_kw(Keyword::Else, "expected 'else'");
            let otherwise = self.parse_expression();
            let span = self.span_from(start);
            expr = self.conditional_expr(expr, condition, otherwise, span);
        }
        self.depth -= 1;
        expr
    }

    fn conditional_expr(
        &mut self,
        then: Expr,
        condition: Expr,
        otherwise: Expr,
        span: Span,
    ) -> Expr {
        let branch = |value: Expr| Expr::Lambda {
            params: Vec::new(),
            defaults: Vec::new(),
            body: Block {
                statements: vec![Stmt::Return {
                    value: Some(value),
                    span,
                }],
            },
            span,
        };
        Expr::Call {
            callee: Box::new(Expr::Ident("_conditional".to_string())),
            args: vec![condition, branch(then), branch(otherwise)],
            span,
        }
    }

    fn parse_logic(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut left = self.parse_not();
        loop {
            let op = if self.eat_kw(Keyword::And) || self.eat_op(Op::AndAnd) {
                BinaryOp::And
            } else if self.eat_kw(Keyword::Or) || self.eat_op(Op::OrOr) {
                BinaryOp::Or
            } else {
                break;
            };
            let right = self.parse_not();
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_not(&mut self) -> Expr {
        let start = self.peek().span.start;
        if self.eat_kw(Keyword::Not) || self.eat_op(Op::Bang) {
            let operand = self.parse_not();
            return Expr::Unary {
                op: UnaryOp::Not,
                operand: Box::new(operand),
                span: self.span_from(start),
            };
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Expr {
        let start = self.peek().span.start;
        let first = self.parse_bit_or();
        let mut operands = vec![first];
        let mut ops = Vec::new();
        while let Some(op) = self.parse_comparison_op() {
            ops.push(op);
            operands.push(self.parse_bit_or());
        }
        if ops.len() > 1 {
            Expr::Chain {
                operands,
                ops,
                span: self.span_from(start),
            }
        } else if let Some(op) = ops.pop() {
            let right = operands.pop().expect("right operand");
            let left = operands.pop().expect("left operand");
            Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            }
        } else {
            operands.pop().expect("operand")
        }
    }

    fn parse_comparison_op(&mut self) -> Option<BinaryOp> {
        let op = match self.peek().kind {
            TokenKind::Op(Op::EqEq) => BinaryOp::Eq,
            TokenKind::Op(Op::NotEq) => BinaryOp::Ne,
            TokenKind::Op(Op::Lt) => BinaryOp::Lt,
            TokenKind::Op(Op::Le) => BinaryOp::Le,
            TokenKind::Op(Op::Gt) => BinaryOp::Gt,
            TokenKind::Op(Op::Ge) => BinaryOp::Ge,
            TokenKind::Keyword(Keyword::In) => BinaryOp::In,
            TokenKind::Keyword(Keyword::Not)
                if matches!(
                    self.tokens.get(self.pos + 1).map(|token| &token.kind),
                    Some(TokenKind::Keyword(Keyword::In))
                ) =>
            {
                self.advance();
                BinaryOp::NotIn
            }
            _ => return self.parse_natural_comparison_op(),
        };
        self.advance();
        Some(op)
    }

    fn parse_natural_comparison_op(&mut self) -> Option<BinaryOp> {
        if self.eat_kw(Keyword::Equals) {
            self.eat_kw(Keyword::To);
            return Some(BinaryOp::Eq);
        }
        if !self.eat_kw(Keyword::Is) {
            return None;
        }
        if self.eat_kw(Keyword::Not) {
            if self.eat_kw(Keyword::Greater) || self.eat_kw(Keyword::More) {
                self.eat_kw(Keyword::Than);
                return Some(BinaryOp::Le);
            }
            if self.eat_kw(Keyword::Less) {
                self.eat_kw(Keyword::Than);
                return Some(BinaryOp::Ge);
            }
            if self.eat_kw(Keyword::At) {
                if self.eat_kw(Keyword::Least) {
                    return Some(BinaryOp::Lt);
                }
                if self.eat_kw(Keyword::Most) {
                    return Some(BinaryOp::Gt);
                }
            }
            self.eat_kw(Keyword::Equal);
            self.eat_kw(Keyword::To);
            return Some(BinaryOp::Ne);
        }
        if self.eat_kw(Keyword::Greater) || self.eat_kw(Keyword::More) {
            self.eat_kw(Keyword::Than);
            if self.eat_kw(Keyword::Or) {
                self.eat_kw(Keyword::Equal);
                self.eat_kw(Keyword::To);
                return Some(BinaryOp::Ge);
            }
            return Some(BinaryOp::Gt);
        }
        if self.eat_kw(Keyword::Less) {
            self.eat_kw(Keyword::Than);
            if self.eat_kw(Keyword::Or) {
                self.eat_kw(Keyword::Equal);
                self.eat_kw(Keyword::To);
                return Some(BinaryOp::Le);
            }
            return Some(BinaryOp::Lt);
        }
        if self.eat_kw(Keyword::At) {
            if self.eat_kw(Keyword::Least) {
                return Some(BinaryOp::Ge);
            }
            if self.eat_kw(Keyword::Most) {
                return Some(BinaryOp::Le);
            }
        }
        self.eat_kw(Keyword::Equal);
        self.eat_kw(Keyword::To);
        Some(BinaryOp::Eq)
    }

    fn parse_bit_or(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut left = self.parse_bit_xor();
        while self.eat_op(Op::Pipe) {
            let right = self.parse_bit_xor();
            left = Expr::Binary {
                op: BinaryOp::BitOr,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_bit_xor(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut left = self.parse_bit_and();
        while self.eat_op(Op::Caret) {
            let right = self.parse_bit_and();
            left = Expr::Binary {
                op: BinaryOp::BitXor,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_bit_and(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut left = self.parse_shift();
        while self.eat_op(Op::Amp) {
            let right = self.parse_shift();
            left = Expr::Binary {
                op: BinaryOp::BitAnd,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_shift(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut left = self.parse_sum();
        loop {
            let op = match self.peek().kind {
                TokenKind::Op(Op::Shl) => BinaryOp::Shl,
                TokenKind::Op(Op::Shr) => BinaryOp::Shr,
                _ => break,
            };
            self.advance();
            let right = self.parse_sum();
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_sum(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut left = self.parse_product();
        loop {
            let op = match self.peek().kind {
                TokenKind::Op(Op::Plus) => BinaryOp::Add,
                TokenKind::Op(Op::Minus) => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_product();
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_product(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut left = self.parse_unary();
        loop {
            let op = match self.peek().kind {
                TokenKind::Op(Op::Star) => BinaryOp::Mul,
                TokenKind::Op(Op::Slash) => BinaryOp::Div,
                TokenKind::Op(Op::FloorDiv) => BinaryOp::FloorDiv,
                TokenKind::Op(Op::Percent) => BinaryOp::Mod,
                TokenKind::Op(Op::At) => BinaryOp::MatMul,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary();
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_unary(&mut self) -> Expr {
        if self.depth >= MAX_EXPR_DEPTH {
            let span = self.peek().span;
            self.diagnostics.push(Diagnostic::error(
                "CTX002",
                "expression nesting is too deep",
                "تعشيش التعبير عميق جدًا",
                span,
            ));
            if !self.at_eof() {
                self.advance();
            }
            return Expr::Null;
        }
        self.depth += 1;
        let expr = self.parse_unary_inner();
        self.depth -= 1;
        expr
    }

    fn parse_unary_inner(&mut self) -> Expr {
        let start = self.peek().span.start;
        if self.eat_kw(Keyword::Await) {
            let value = self.parse_unary();
            return Expr::Await {
                value: Box::new(value),
                span: self.span_from(start),
            };
        }
        if self.eat_op(Op::Minus) {
            if self.peek().kind == TokenKind::MinMagnitude {
                self.advance();
                return Expr::Int(i64::MIN);
            }
            let operand = self.parse_unary();
            return Expr::Unary {
                op: UnaryOp::Neg,
                operand: Box::new(operand),
                span: self.span_from(start),
            };
        }
        if self.eat_op(Op::Tilde) {
            let operand = self.parse_unary();
            return Expr::Unary {
                op: UnaryOp::BitNot,
                operand: Box::new(operand),
                span: self.span_from(start),
            };
        }
        self.parse_power()
    }

    fn parse_power(&mut self) -> Expr {
        let start = self.peek().span.start;
        let left = self.parse_postfix();
        if self.eat_op(Op::Power) {
            let right = self.parse_unary();
            return Expr::Binary {
                op: BinaryOp::Pow,
                left: Box::new(left),
                right: Box::new(right),
                span: self.span_from(start),
            };
        }
        left
    }

    fn parse_postfix(&mut self) -> Expr {
        let start = self.peek().span.start;
        let mut expr = self.parse_primary();
        loop {
            if self.eat_op(Op::Dot) {
                let name = match self.expect_member_name("expected member name") {
                    Some(name) => name,
                    None => break,
                };
                if self.check_op(Op::LParen) {
                    self.advance();
                    let args = self.parse_call_arguments();
                    expr = Expr::MethodCall {
                        object: Box::new(expr),
                        name,
                        args,
                        span: self.span_from(start),
                    };
                } else {
                    expr = Expr::Member {
                        object: Box::new(expr),
                        name,
                        span: self.span_from(start),
                    };
                }
            } else if self.check_op(Op::LBracket) && self.bracket_is_adjacent() {
                self.advance();
                let first = if self.check_op(Op::Colon) {
                    None
                } else {
                    Some(self.parse_expression())
                };
                if self.eat_op(Op::Colon) {
                    let last = if self.check_op(Op::RBracket) {
                        None
                    } else {
                        Some(self.parse_expression())
                    };
                    self.expect_op(Op::RBracket, "expected ']'");
                    let mut args = vec![expr];
                    args.push(first.unwrap_or(Expr::Int(0)));
                    args.push(last.unwrap_or(Expr::Int(i64::MAX)));
                    expr = Expr::Call {
                        callee: Box::new(Expr::Ident("slice".to_string())),
                        args,
                        span: self.span_from(start),
                    };
                } else {
                    let index = first.unwrap_or(Expr::Null);
                    self.expect_op(Op::RBracket, "expected ']'");
                    expr = Expr::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                        span: self.span_from(start),
                    };
                }
            } else if self.eat_op(Op::LParen) {
                let args = self.parse_call_arguments();
                expr = Expr::Call {
                    callee: Box::new(expr),
                    args,
                    span: self.span_from(start),
                };
            } else {
                break;
            }
        }
        if is_callable(&expr) && self.is_expr_start() {
            let mut args = Vec::new();
            while self.is_expr_start() {
                args.push(self.parse_expression());
            }
            expr = Expr::Call {
                callee: Box::new(expr),
                args,
                span: self.span_from(start),
            };
        } else if is_callable(&expr) && self.is_negative_argument_start() {
            let arg = self.parse_expression();
            expr = Expr::Call {
                callee: Box::new(expr),
                args: vec![arg],
                span: self.span_from(start),
            };
        }
        expr
    }

    fn parse_call_arguments(&mut self) -> Vec<Expr> {
        let mut args = Vec::new();
        self.skip_layout();
        if !self.check_op(Op::RParen) {
            loop {
                args.push(self.parse_argument());
                self.skip_layout();
                if !self.eat_op(Op::Comma) || self.check_op(Op::RParen) {
                    break;
                }
                self.skip_layout();
            }
        }
        self.skip_layout();
        self.expect_op(Op::RParen, "expected ')'");
        args
    }

    fn parse_argument(&mut self) -> Expr {
        let Some(name) = self.keyword_argument_name() else {
            return self.parse_expression();
        };
        let start = self.peek().span.start;
        self.advance();
        self.advance();
        let value = self.parse_expression();
        Expr::Kwarg {
            name,
            value: Box::new(value),
            span: self.span_from(start),
        }
    }

    fn keyword_argument_name(&self) -> Option<String> {
        let name = match &self.peek().kind {
            TokenKind::Ident(name) => name.clone(),
            TokenKind::Keyword(keyword) if Self::is_soft_keyword(*keyword) => {
                keyword.as_str().to_string()
            }
            _ => return None,
        };
        matches!(
            self.tokens.get(self.pos + 1).map(|token| &token.kind),
            Some(TokenKind::Op(Op::Assign))
        )
        .then_some(name)
    }

    fn is_expr_start(&self) -> bool {
        // `{` starts a block after a condition, so it is not an implicit
        // call argument; write `f({...})` for a dictionary argument.
        matches!(
            self.peek().kind,
            TokenKind::Int(_)
                | TokenKind::MinMagnitude
                | TokenKind::Float(_)
                | TokenKind::Str(_)
                | TokenKind::FStr(_)
                | TokenKind::Ident(_)
                | TokenKind::Keyword(Keyword::Each)
                | TokenKind::Keyword(Keyword::Times)
                | TokenKind::Keyword(Keyword::True)
                | TokenKind::Keyword(Keyword::False)
                | TokenKind::Keyword(Keyword::Null)
                | TokenKind::Keyword(Keyword::Await)
                | TokenKind::Op(Op::LParen)
                | TokenKind::Op(Op::LBracket)
        )
    }

    fn parse_primary(&mut self) -> Expr {
        let token = self.peek().clone();
        if matches!(
            token.kind,
            TokenKind::Newline
                | TokenKind::Dedent
                | TokenKind::Op(Op::RBrace)
                | TokenKind::Op(Op::Semicolon)
                | TokenKind::Eof
        ) {
            let diagnostic = self.expected_expression(&token);
            self.diagnostics.push(diagnostic);
            return Expr::Null;
        }
        self.advance();
        match token.kind {
            TokenKind::Int(value) => Expr::Int(value),
            TokenKind::MinMagnitude => {
                self.diagnostics.push(Diagnostic::error(
                    "CTX001",
                    "integer literal is out of range",
                    "العدد الصحيح خارج النطاق",
                    token.span,
                ));
                Expr::Int(0)
            }
            TokenKind::Float(value) => Expr::Float(value),
            TokenKind::Str(value) => Expr::Str(value),
            TokenKind::FStr(parts) => {
                let mut result = Expr::Str(String::new());
                for part in parts {
                    let piece = match part {
                        FStrPart::Literal(text) => Expr::Str(text),
                        FStrPart::Expr(source, offset) => {
                            let (expr, mut diagnostics) =
                                parse_expression_fragment(&source, token.span.source);
                            for diagnostic in &mut diagnostics {
                                diagnostic.span.start += offset;
                                diagnostic.span.end += offset;
                                diagnostic.line = None;
                            }
                            self.diagnostics.extend(diagnostics);
                            Expr::Call {
                                callee: Box::new(Expr::Ident("str".to_string())),
                                args: vec![expr],
                                span: token.span,
                            }
                        }
                    };
                    result = Expr::Binary {
                        op: BinaryOp::Add,
                        left: Box::new(result),
                        right: Box::new(piece),
                        span: token.span,
                    };
                }
                result
            }
            TokenKind::Ident(name) => Expr::Ident(name),
            TokenKind::Keyword(keyword) if Self::is_soft_keyword(keyword) => {
                Expr::Ident(keyword.as_str().to_string())
            }
            TokenKind::Keyword(Keyword::True) => Expr::Bool(true),
            TokenKind::Keyword(Keyword::False) => Expr::Bool(false),
            TokenKind::Keyword(Keyword::Null) => Expr::Null,
            TokenKind::Keyword(Keyword::Input) => Expr::Ident("input".to_string()),
            TokenKind::Keyword(Keyword::Set) => Expr::Ident("set".to_string()),
            TokenKind::Keyword(Keyword::Repeat) => Expr::Ident("repeat".to_string()),
            TokenKind::Keyword(Keyword::Lambda) => {
                let mut params = Vec::new();
                let mut defaults = Vec::new();
                self.skip_layout();
                let parenthesized = self.eat_op(Op::LParen);
                loop {
                    self.skip_layout();
                    if parenthesized && self.check_op(Op::RParen) {
                        break;
                    }
                    let variadic = self.eat_op(Op::Star);
                    match self.peek().kind.clone() {
                        TokenKind::Ident(name) => {
                            self.advance();
                            if variadic {
                                params.push(format!("*{name}"));
                                defaults.push(None);
                                break;
                            }
                            params.push(name);
                            defaults.push(if self.eat_op(Op::Assign) {
                                Some(self.parse_expression())
                            } else {
                                None
                            });
                        }
                        _ => break,
                    }
                    if self.eat_op(Op::Comma) {
                        continue;
                    }
                    if !matches!(self.peek().kind, TokenKind::Ident(_)) {
                        break;
                    }
                }
                if parenthesized {
                    self.expect_op(Op::RParen, "expected ')'");
                }
                self.expect_op(Op::Colon, "expected ':' after lambda parameters");
                let value = self.parse_expression();
                let span = self.span_from(token.span.start);
                Expr::Lambda {
                    params,
                    defaults,
                    body: Block {
                        statements: vec![Stmt::Return {
                            value: Some(value),
                            span,
                        }],
                    },
                    span,
                }
            }
            TokenKind::Op(Op::LParen) => {
                self.skip_layout();
                let expr = self.parse_expression();
                self.skip_layout();
                self.expect_op(Op::RParen, "expected ')'");
                expr
            }
            TokenKind::Op(Op::LBracket) => self.parse_list(),
            TokenKind::Op(Op::LBrace) => self.parse_dict(),
            _ => {
                let diagnostic = self.expected_expression(&token);
                self.diagnostics.push(diagnostic);
                Expr::Null
            }
        }
    }

    fn expected_expression(&self, token: &Token) -> Diagnostic {
        let hint = match &token.kind {
            TokenKind::Op(Op::Assign) => Some(
                "assignment is a statement; write 'set x to ...' and use '==' to compare"
                    .to_string(),
            ),
            _ => None,
        };
        let mut diagnostic = Diagnostic::error(
            "CTX002",
            "expected an expression",
            "متوقع تعبير",
            token.span,
        );
        diagnostic.hint = hint;
        diagnostic
    }

    fn parse_list(&mut self) -> Expr {
        let mut items = Vec::new();
        self.skip_layout();
        if !self.check_op(Op::RBracket) {
            let first = self.parse_expression();
            if self.eat_kw(Keyword::For) {
                let (name, iterable, condition) = self.parse_comprehension_clause();
                self.skip_layout();
                self.expect_op(Op::RBracket, "expected ']'");
                return self.comprehension_call(
                    "_list_comp",
                    iterable,
                    vec![first],
                    condition,
                    name,
                );
            }
            items.push(first);
            self.skip_layout();
            while self.eat_op(Op::Comma) && !self.check_op(Op::RBracket) {
                items.push(self.parse_expression());
                self.skip_layout();
            }
        }
        self.skip_layout();
        self.expect_op(Op::RBracket, "expected ']'");
        Expr::List(items)
    }

    fn parse_comprehension_clause(&mut self) -> (String, Expr, Option<Expr>) {
        let name = match self.peek().kind.clone() {
            TokenKind::Ident(name) => {
                self.advance();
                name
            }
            _ => {
                self.diagnostics.push(Diagnostic::error(
                    "CTX002",
                    "expected a loop variable after 'for'",
                    "متوقع متغير حلقة بعد 'for'",
                    self.peek().span,
                ));
                "_".to_string()
            }
        };
        self.expect_kw(
            Keyword::In,
            "expected 'in' after the comprehension variable",
        );
        let iterable = self.parse_logic();
        let condition = if self.eat_kw(Keyword::If) {
            Some(self.parse_logic())
        } else {
            None
        };
        (name, iterable, condition)
    }

    fn comprehension_call(
        &mut self,
        native: &str,
        iterable: Expr,
        values: Vec<Expr>,
        condition: Option<Expr>,
        name: String,
    ) -> Expr {
        let span = self.previous_span();
        let mut args = vec![iterable];
        for value in values {
            args.push(self.lambda_with_param(&name, value, span));
        }
        if let Some(condition) = condition {
            args.push(self.lambda_with_param(&name, condition, span));
        }
        Expr::Call {
            callee: Box::new(Expr::Ident(native.to_string())),
            args,
            span,
        }
    }

    fn lambda_with_param(&mut self, param: &str, value: Expr, span: Span) -> Expr {
        Expr::Lambda {
            params: vec![param.to_string()],
            defaults: vec![None],
            body: Block {
                statements: vec![Stmt::Return {
                    value: Some(value),
                    span,
                }],
            },
            span,
        }
    }

    fn parse_dict(&mut self) -> Expr {
        let start = self.previous_span().start;
        self.skip_layout();
        if self.check_op(Op::RBrace) {
            self.advance();
            return Expr::Dict(Vec::new());
        }
        let first = self.parse_expression();
        if self.eat_kw(Keyword::For) {
            let (name, iterable, condition) = self.parse_comprehension_clause();
            self.skip_layout();
            self.expect_op(Op::RBrace, "expected '}'");
            let list =
                self.comprehension_call("_list_comp", iterable, vec![first], condition, name);
            return Expr::Call {
                callee: Box::new(Expr::Ident("set".to_string())),
                args: vec![list],
                span: self.span_from(start),
            };
        }
        if self.eat_op(Op::Colon) {
            let value = self.parse_expression();
            if self.eat_kw(Keyword::For) {
                let (name, iterable, condition) = self.parse_comprehension_clause();
                self.skip_layout();
                self.expect_op(Op::RBrace, "expected '}'");
                return self.comprehension_call(
                    "_dict_comp",
                    iterable,
                    vec![first, value],
                    condition,
                    name,
                );
            }
            let mut entries = vec![(first, value)];
            self.skip_layout();
            while self.eat_op(Op::Comma) && !self.check_op(Op::RBrace) {
                let key = self.parse_expression();
                self.expect_op(Op::Colon, "expected ':'");
                let value = self.parse_expression();
                entries.push((key, value));
                self.skip_layout();
            }
            self.skip_layout();
            self.expect_op(Op::RBrace, "expected '}'");
            return Expr::Dict(entries);
        }
        let mut items = vec![first];
        self.skip_layout();
        while self.eat_op(Op::Comma) && !self.check_op(Op::RBrace) {
            items.push(self.parse_expression());
            self.skip_layout();
        }
        self.expect_op(Op::RBrace, "expected '}'");
        Expr::Call {
            callee: Box::new(Expr::Ident("set".to_string())),
            args: vec![Expr::List(items)],
            span: self.span_from(start),
        }
    }

    fn is_soft_keyword(keyword: Keyword) -> bool {
        matches!(
            keyword,
            Keyword::At
                | Keyword::Greater
                | Keyword::More
                | Keyword::Less
                | Keyword::Than
                | Keyword::Least
                | Keyword::Most
                | Keyword::Equal
                | Keyword::Equals
                | Keyword::Each
                | Keyword::Times
        )
    }

    fn is_negative_argument_start(&self) -> bool {
        let Some(minus) = self.tokens.get(self.pos) else {
            return false;
        };
        let Some(next) = self.tokens.get(self.pos + 1) else {
            return false;
        };
        matches!(minus.kind, TokenKind::Op(Op::Minus))
            && matches!(next.kind, TokenKind::Int(_) | TokenKind::Float(_))
            && minus.span.end == next.span.start
            && self
                .tokens
                .get(self.pos.wrapping_sub(1))
                .map(|previous| previous.span.end < minus.span.start)
                .unwrap_or(false)
    }

    fn bracket_is_adjacent(&self) -> bool {
        self.tokens
            .get(self.pos.wrapping_sub(1))
            .map(|previous| previous.span.end == self.peek().span.start)
            .unwrap_or(false)
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len().saturating_sub(1))]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if self.pos < self.tokens.len().saturating_sub(1) {
            self.pos += 1;
        }
        token
    }

    fn previous_span(&self) -> Span {
        self.tokens[self.pos.saturating_sub(1)].span
    }

    fn span_from(&self, start: u32) -> Span {
        Span {
            source: self.source_id,
            start,
            end: self.previous_span().end.max(start),
        }
    }

    fn check_op(&self, op: Op) -> bool {
        matches!(self.peek().kind, TokenKind::Op(candidate) if candidate == op)
    }

    fn eat_op(&mut self, op: Op) -> bool {
        if self.check_op(op) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn eat_compound_assign(&mut self) -> Option<BinaryOp> {
        let op = match self.peek().kind {
            TokenKind::Op(Op::PlusAssign) => BinaryOp::Add,
            TokenKind::Op(Op::MinusAssign) => BinaryOp::Sub,
            TokenKind::Op(Op::StarAssign) => BinaryOp::Mul,
            TokenKind::Op(Op::SlashAssign) => BinaryOp::Div,
            TokenKind::Op(Op::FloorDivAssign) => BinaryOp::FloorDiv,
            TokenKind::Op(Op::PercentAssign) => BinaryOp::Mod,
            TokenKind::Op(Op::PowerAssign) => BinaryOp::Pow,
            TokenKind::Op(Op::AmpAssign) => BinaryOp::BitAnd,
            TokenKind::Op(Op::PipeAssign) => BinaryOp::BitOr,
            TokenKind::Op(Op::CaretAssign) => BinaryOp::BitXor,
            TokenKind::Op(Op::ShlAssign) => BinaryOp::Shl,
            TokenKind::Op(Op::ShrAssign) => BinaryOp::Shr,
            _ => return None,
        };
        self.advance();
        Some(op)
    }

    fn expect_op(&mut self, op: Op, message: &'static str) {
        if !self.eat_op(op) {
            let span = self.peek().span;
            self.diagnostics
                .push(Diagnostic::error("CTX002", message, "رمز غير متوقع", span));
        }
    }

    fn eat_func_keyword(&mut self) -> bool {
        self.eat_kw(Keyword::Func) || self.eat_kw(Keyword::Function) || self.eat_kw(Keyword::Method)
    }

    fn expect_func_keyword(&mut self, message: &'static str) {
        if !self.eat_func_keyword() {
            let span = self.peek().span;
            self.diagnostics
                .push(Diagnostic::error("CTX002", message, "رمز غير متوقع", span));
        }
    }

    fn eat_kw(&mut self, keyword: Keyword) -> bool {
        if matches!(self.peek().kind, TokenKind::Keyword(candidate) if candidate == keyword) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_kw(&mut self, keyword: Keyword, message: &'static str) {
        if !self.eat_kw(keyword) {
            let span = self.peek().span;
            self.diagnostics
                .push(Diagnostic::error("CTX002", message, "رمز غير متوقع", span));
        }
    }

    fn eat_ident_named(&mut self, name: &str) -> bool {
        if let TokenKind::Ident(found) = &self.peek().kind
            && found == name
        {
            self.advance();
            return true;
        }
        false
    }

    fn eat_kind(&mut self, kind: TokenKind) -> bool {
        if self.peek().kind == kind {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_member_name(&mut self, message: &'static str) -> Option<String> {
        match self.peek().kind.clone() {
            TokenKind::Ident(name) => {
                self.advance();
                Some(name)
            }
            TokenKind::Keyword(keyword) => {
                self.advance();
                Some(keyword.as_str().to_string())
            }
            _ => {
                let span = self.peek().span;
                self.diagnostics
                    .push(Diagnostic::error("CTX002", message, "متوقع اسم", span));
                None
            }
        }
    }

    fn expect_function_name(&mut self) -> Option<String> {
        if let TokenKind::Keyword(keyword) = self.peek().kind
            && Self::is_soft_keyword(keyword)
        {
            self.advance();
            return Some(keyword.as_str().to_string());
        }
        self.expect_ident("expected function name")
    }

    fn expect_ident(&mut self, message: &'static str) -> Option<String> {
        match self.peek().kind.clone() {
            TokenKind::Ident(name) => {
                self.advance();
                Some(name)
            }
            TokenKind::Keyword(keyword) if Self::is_soft_keyword(keyword) => {
                self.advance();
                Some(keyword.as_str().to_string())
            }
            TokenKind::Keyword(keyword) => {
                let span = self.peek().span;
                self.advance();
                self.diagnostics.push(Diagnostic::error(
                    "CTX002",
                    format!(
                        "'{}' is a reserved word and cannot be used here; {message}",
                        keyword.as_str()
                    ),
                    format!(
                        "'{}' كلمة محجوزة ولا يمكن استخدامها هنا؛ {message}",
                        keyword.as_str()
                    ),
                    span,
                ));
                None
            }
            _ => {
                let span = self.peek().span;
                self.diagnostics
                    .push(Diagnostic::error("CTX002", message, "متوقع اسم", span));
                None
            }
        }
    }
}

fn is_callable(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Ident(_) | Expr::Member { .. } | Expr::Index { .. } | Expr::Call { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    #[test]
    fn stray_brace_terminates_with_diagnostics() {
        let lexed = lex("}\n", 0);
        let parsed = parse(lexed.tokens, 0);
        assert!(!parsed.diagnostics.is_empty());
    }

    #[test]
    fn deeply_nested_expressions_are_rejected_without_stack_overflow() {
        let source = format!("set x to {}1{}\n", "[".repeat(200), "]".repeat(200));
        let lexed = lex(&source, 0);
        let parsed = parse(lexed.tokens, 0);
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message_en.contains("nesting")),
            "{:?}",
            parsed.diagnostics
        );
    }

    #[test]
    fn long_unary_chains_are_rejected_without_stack_overflow() {
        let source = format!("set x to {}1\n", "-".repeat(2000));
        let lexed = lex(&source, 0);
        let parsed = parse(lexed.tokens, 0);
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message_en.contains("nesting")),
            "{:?}",
            parsed.diagnostics
        );
    }

    #[test]
    fn reserved_at_is_a_function_and_member_name() {
        let source = "class P {\n  func at {\n    return 7\n  }\n}\np = P()\nshow p.at()\n";
        let lexed = lex(source, 0);
        let parsed = parse(lexed.tokens, 0);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    }
}
