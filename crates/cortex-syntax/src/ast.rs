use crate::source::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub statements: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Assign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    Unpack {
        targets: Vec<Expr>,
        value: Expr,
        span: Span,
    },
    Decorated {
        decorator: Expr,
        target: Box<Stmt>,
        span: Span,
    },
    Show {
        value: Expr,
        span: Span,
    },
    If {
        branches: Vec<(Expr, Block)>,
        else_body: Option<Block>,
        span: Span,
    },
    Repeat {
        count: Expr,
        body: Block,
        span: Span,
    },
    While {
        condition: Expr,
        body: Block,
        span: Span,
    },
    For {
        name: String,
        iterable: Expr,
        body: Block,
        span: Span,
    },
    Func {
        name: String,
        params: Vec<String>,
        defaults: Vec<Option<Expr>>,
        body: Block,
        is_async: bool,
        span: Span,
    },
    Class {
        name: String,
        base: Option<String>,
        body: Block,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    Input {
        name: String,
        span: Span,
    },
    Try {
        body: Block,
        catch_name: Option<String>,
        catch_body: Block,
        has_catch: bool,
        else_body: Option<Block>,
        finally_body: Option<Block>,
        span: Span,
    },
    Throw {
        value: Expr,
        span: Span,
    },
    Match {
        subject: Expr,
        arms: Vec<(MatchPattern, Block)>,
        else_body: Option<Block>,
        span: Span,
    },
    Pass {
        span: Span,
    },
    Expr {
        expr: Expr,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum MatchPattern {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    Value(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    Ident(String),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
        span: Span,
    },
    Await {
        value: Box<Expr>,
        span: Span,
    },
    Lambda {
        params: Vec<String>,
        defaults: Vec<Option<Expr>>,
        body: Block,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    Chain {
        operands: Vec<Expr>,
        ops: Vec<BinaryOp>,
        span: Span,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    MethodCall {
        object: Box<Expr>,
        name: String,
        args: Vec<Expr>,
        span: Span,
    },
    Member {
        object: Box<Expr>,
        name: String,
        span: Span,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    Kwarg {
        name: String,
        value: Box<Expr>,
        span: Span,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    MatMul,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    In,
    NotIn,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

enum RefNode<'a> {
    Stmt(&'a Stmt),
    Expr(&'a Expr),
}

/// Maximum depth of a statement tree, measured over both statements and
/// expressions. Flat sequences stay shallow regardless of their length.
pub(crate) fn stmt_depth(stmt: &Stmt) -> usize {
    node_depth(RefNode::Stmt(stmt))
}

/// Maximum depth of an expression tree, measured iteratively.
pub(crate) fn expr_depth(expr: &Expr) -> usize {
    node_depth(RefNode::Expr(expr))
}

fn node_depth(root: RefNode<'_>) -> usize {
    let mut max = 0;
    let mut stack = vec![(root, 1usize)];
    while let Some((node, depth)) = stack.pop() {
        max = max.max(depth);
        match node {
            RefNode::Expr(expr) => match expr {
                Expr::Int(_)
                | Expr::Float(_)
                | Expr::Str(_)
                | Expr::Bool(_)
                | Expr::Null
                | Expr::Ident(_) => {}
                Expr::List(items) => {
                    stack.extend(items.iter().map(|item| (RefNode::Expr(item), depth + 1)));
                }
                Expr::Dict(entries) => {
                    for (key, value) in entries {
                        stack.push((RefNode::Expr(key), depth + 1));
                        stack.push((RefNode::Expr(value), depth + 1));
                    }
                }
                Expr::Unary { operand, .. } | Expr::Await { value: operand, .. } => {
                    stack.push((RefNode::Expr(operand), depth + 1));
                }
                Expr::Lambda { body, .. } => {
                    stack.extend(
                        body.statements
                            .iter()
                            .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                    );
                }
                Expr::Binary { left, right, .. } => {
                    stack.push((RefNode::Expr(left), depth + 1));
                    stack.push((RefNode::Expr(right), depth + 1));
                }
                Expr::Chain { operands, .. } => {
                    stack.extend(
                        operands
                            .iter()
                            .map(|operand| (RefNode::Expr(operand), depth + 1)),
                    );
                }
                Expr::Call { callee, args, .. } => {
                    stack.push((RefNode::Expr(callee), depth + 1));
                    stack.extend(args.iter().map(|arg| (RefNode::Expr(arg), depth + 1)));
                }
                Expr::MethodCall { object, args, .. } => {
                    stack.push((RefNode::Expr(object), depth + 1));
                    stack.extend(args.iter().map(|arg| (RefNode::Expr(arg), depth + 1)));
                }
                Expr::Member { object, .. } => {
                    stack.push((RefNode::Expr(object), depth + 1));
                }
                Expr::Index { object, index, .. } => {
                    stack.push((RefNode::Expr(object), depth + 1));
                    stack.push((RefNode::Expr(index), depth + 1));
                }
                Expr::Kwarg { value, .. } => {
                    stack.push((RefNode::Expr(value), depth + 1));
                }
            },
            RefNode::Stmt(statement) => match statement {
                Stmt::Assign { target, value, .. } => {
                    stack.push((RefNode::Expr(target), depth + 1));
                    stack.push((RefNode::Expr(value), depth + 1));
                }
                Stmt::Unpack { targets, value, .. } => {
                    stack.extend(
                        targets
                            .iter()
                            .map(|target| (RefNode::Expr(target), depth + 1)),
                    );
                    stack.push((RefNode::Expr(value), depth + 1));
                }
                Stmt::Decorated {
                    decorator, target, ..
                } => {
                    stack.push((RefNode::Expr(decorator), depth + 1));
                    stack.push((RefNode::Stmt(target), depth + 1));
                }
                Stmt::Show { value, .. } | Stmt::Throw { value, .. } => {
                    stack.push((RefNode::Expr(value), depth + 1));
                }
                Stmt::If {
                    branches,
                    else_body,
                    ..
                } => {
                    for (condition, body) in branches {
                        stack.push((RefNode::Expr(condition), depth + 1));
                        stack.extend(
                            body.statements
                                .iter()
                                .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                        );
                    }
                    if let Some(body) = else_body {
                        stack.extend(
                            body.statements
                                .iter()
                                .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                        );
                    }
                }
                Stmt::Repeat { count, body, .. } => {
                    stack.push((RefNode::Expr(count), depth + 1));
                    stack.extend(
                        body.statements
                            .iter()
                            .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                    );
                }
                Stmt::While {
                    condition, body, ..
                } => {
                    stack.push((RefNode::Expr(condition), depth + 1));
                    stack.extend(
                        body.statements
                            .iter()
                            .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                    );
                }
                Stmt::For { iterable, body, .. } => {
                    stack.push((RefNode::Expr(iterable), depth + 1));
                    stack.extend(
                        body.statements
                            .iter()
                            .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                    );
                }
                Stmt::Func { defaults, body, .. } => {
                    for default in defaults.iter().flatten() {
                        stack.push((RefNode::Expr(default), depth + 1));
                    }
                    stack.extend(
                        body.statements
                            .iter()
                            .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                    );
                }
                Stmt::Class { body, .. } => {
                    stack.extend(
                        body.statements
                            .iter()
                            .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                    );
                }
                Stmt::Return { value, .. } => {
                    if let Some(value) = value {
                        stack.push((RefNode::Expr(value), depth + 1));
                    }
                }
                Stmt::Try {
                    body,
                    catch_body,
                    else_body,
                    finally_body,
                    ..
                } => {
                    for block in [
                        Some(body),
                        Some(catch_body),
                        else_body.as_ref(),
                        finally_body.as_ref(),
                    ] {
                        let Some(block) = block else { continue };
                        stack.extend(
                            block
                                .statements
                                .iter()
                                .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                        );
                    }
                }
                Stmt::Match {
                    subject,
                    arms,
                    else_body,
                    ..
                } => {
                    stack.push((RefNode::Expr(subject), depth + 1));
                    for (_, body) in arms {
                        stack.extend(
                            body.statements
                                .iter()
                                .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                        );
                    }
                    if let Some(body) = else_body {
                        stack.extend(
                            body.statements
                                .iter()
                                .map(|statement| (RefNode::Stmt(statement), depth + 1)),
                        );
                    }
                }
                Stmt::Expr { expr, .. } => {
                    stack.push((RefNode::Expr(expr), depth + 1));
                }
                Stmt::Break { .. }
                | Stmt::Continue { .. }
                | Stmt::Input { .. }
                | Stmt::Pass { .. } => {}
            },
        }
    }
    max
}

enum OwnedNode {
    Stmt(Stmt),
    Expr(Expr),
}

/// Drops a statement tree without recursing, so a rejected deeply nested
/// expression cannot overflow the stack while it is freed.
pub(crate) fn drop_stmt_iterative(stmt: Stmt) {
    drop_nodes(OwnedNode::Stmt(stmt));
}

pub(crate) fn drop_expr_iterative(expr: Expr) {
    drop_nodes(OwnedNode::Expr(expr));
}

fn drop_nodes(root: OwnedNode) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node {
            OwnedNode::Expr(expr) => match expr {
                Expr::List(items) => stack.extend(items.into_iter().map(OwnedNode::Expr)),
                Expr::Dict(entries) => {
                    for (key, value) in entries {
                        stack.push(OwnedNode::Expr(key));
                        stack.push(OwnedNode::Expr(value));
                    }
                }
                Expr::Unary { operand, .. } | Expr::Await { value: operand, .. } => {
                    stack.push(OwnedNode::Expr(*operand));
                }
                Expr::Lambda { defaults, body, .. } => {
                    stack.extend(defaults.into_iter().flatten().map(OwnedNode::Expr));
                    stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                }
                Expr::Binary { left, right, .. } => {
                    stack.push(OwnedNode::Expr(*left));
                    stack.push(OwnedNode::Expr(*right));
                }
                Expr::Chain { operands, .. } => {
                    stack.extend(operands.into_iter().map(OwnedNode::Expr));
                }
                Expr::Call { callee, args, .. } => {
                    stack.push(OwnedNode::Expr(*callee));
                    stack.extend(args.into_iter().map(OwnedNode::Expr));
                }
                Expr::MethodCall { object, args, .. } => {
                    stack.push(OwnedNode::Expr(*object));
                    stack.extend(args.into_iter().map(OwnedNode::Expr));
                }
                Expr::Member { object, .. } => stack.push(OwnedNode::Expr(*object)),
                Expr::Index { object, index, .. } => {
                    stack.push(OwnedNode::Expr(*object));
                    stack.push(OwnedNode::Expr(*index));
                }
                Expr::Kwarg { value, .. } => stack.push(OwnedNode::Expr(*value)),
                Expr::Int(_)
                | Expr::Float(_)
                | Expr::Str(_)
                | Expr::Bool(_)
                | Expr::Null
                | Expr::Ident(_) => {}
            },
            OwnedNode::Stmt(statement) => match statement {
                Stmt::Assign { target, value, .. } => {
                    stack.push(OwnedNode::Expr(target));
                    stack.push(OwnedNode::Expr(value));
                }
                Stmt::Unpack { targets, value, .. } => {
                    stack.extend(targets.into_iter().map(OwnedNode::Expr));
                    stack.push(OwnedNode::Expr(value));
                }
                Stmt::Decorated {
                    decorator, target, ..
                } => {
                    stack.push(OwnedNode::Expr(decorator));
                    stack.push(OwnedNode::Stmt(*target));
                }
                Stmt::Show { value, .. } | Stmt::Throw { value, .. } => {
                    stack.push(OwnedNode::Expr(value));
                }
                Stmt::If {
                    branches,
                    else_body,
                    ..
                } => {
                    for (condition, body) in branches {
                        stack.push(OwnedNode::Expr(condition));
                        stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                    }
                    if let Some(body) = else_body {
                        stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                    }
                }
                Stmt::Repeat { count, body, .. } => {
                    stack.push(OwnedNode::Expr(count));
                    stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                }
                Stmt::While {
                    condition, body, ..
                } => {
                    stack.push(OwnedNode::Expr(condition));
                    stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                }
                Stmt::For { iterable, body, .. } => {
                    stack.push(OwnedNode::Expr(iterable));
                    stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                }
                Stmt::Func { defaults, body, .. } => {
                    stack.extend(defaults.into_iter().flatten().map(OwnedNode::Expr));
                    stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                }
                Stmt::Class { body, .. } => {
                    stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                }
                Stmt::Return { value, .. } => {
                    if let Some(value) = value {
                        stack.push(OwnedNode::Expr(value));
                    }
                }
                Stmt::Try {
                    body,
                    catch_body,
                    else_body,
                    finally_body,
                    ..
                } => {
                    stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                    stack.extend(catch_body.statements.into_iter().map(OwnedNode::Stmt));
                    if let Some(block) = else_body {
                        stack.extend(block.statements.into_iter().map(OwnedNode::Stmt));
                    }
                    if let Some(block) = finally_body {
                        stack.extend(block.statements.into_iter().map(OwnedNode::Stmt));
                    }
                }
                Stmt::Match {
                    subject,
                    arms,
                    else_body,
                    ..
                } => {
                    stack.push(OwnedNode::Expr(subject));
                    for (_, body) in arms {
                        stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                    }
                    if let Some(body) = else_body {
                        stack.extend(body.statements.into_iter().map(OwnedNode::Stmt));
                    }
                }
                Stmt::Expr { expr, .. } => stack.push(OwnedNode::Expr(expr)),
                Stmt::Break { .. }
                | Stmt::Continue { .. }
                | Stmt::Input { .. }
                | Stmt::Pass { .. } => {}
            },
        }
    }
}
