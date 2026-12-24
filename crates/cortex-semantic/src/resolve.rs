use std::collections::HashSet;

use cortex_syntax::ast::{Block, Expr, Program, Stmt};
use cortex_syntax::{Diagnostic, Span};

#[derive(Clone, Debug, Default)]
pub struct ResolveOutput {
    pub diagnostics: Vec<Diagnostic>,
}

pub fn resolve(program: &Program) -> ResolveOutput {
    let mut resolver = Resolver {
        diagnostics: Vec::new(),
        function_names: HashSet::new(),
        class_names: HashSet::new(),
        function_depth: 0,
        loop_depth: 0,
        known: HashSet::new(),
        source: None,
    };
    resolver.collect_block(&program.statements);
    resolver.block(&program.statements);
    ResolveOutput {
        diagnostics: resolver.diagnostics,
    }
}

/// Resolves a program and reports names that are neither defined in the program
/// nor in `known` (the runtime's native function names).
pub fn resolve_with_known(program: &Program, known: &HashSet<String>) -> ResolveOutput {
    resolve_with_known_source(program, known, None)
}

/// Resolves a program while using `source` to point diagnostics at the exact
/// identifier instead of the enclosing expression.
pub fn resolve_with_known_source(
    program: &Program,
    known: &HashSet<String>,
    source: Option<&str>,
) -> ResolveOutput {
    let mut resolver = Resolver {
        diagnostics: Vec::new(),
        function_names: HashSet::new(),
        class_names: HashSet::new(),
        function_depth: 0,
        loop_depth: 0,
        known: known.clone(),
        source,
    };
    resolver.known.insert("me".to_string());
    resolver.collect_block(&program.statements);
    resolver.block(&program.statements);
    resolver.check_block(&program.statements);
    ResolveOutput {
        diagnostics: resolver.diagnostics,
    }
}

struct Resolver<'a> {
    diagnostics: Vec<Diagnostic>,
    function_names: HashSet<String>,
    class_names: HashSet<String>,
    function_depth: usize,
    loop_depth: usize,
    known: HashSet<String>,
    source: Option<&'a str>,
}

impl Resolver<'_> {
    fn block(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Func {
                name,
                params,
                body,
                span,
                ..
            } => {
                if self.function_depth >= 64 {
                    self.error(
                        "CTX204",
                        "functions are nested too deeply",
                        "الدوال المتداخلة أعمق من الحد المسموح",
                        *span,
                    );
                } else if self.function_depth == 0 && !self.function_names.insert(name.clone()) {
                    self.error(
                        "CTX201",
                        format!("function '{name}' is defined more than once"),
                        "تم تعريف الدالة أكثر من مرة",
                        *span,
                    );
                }
                let mut seen = HashSet::new();
                for param in params {
                    if !seen.insert(param) {
                        self.error(
                            "CTX201",
                            format!("parameter '{param}' is duplicated"),
                            "تم تكرار اسم المعامل",
                            *span,
                        );
                    }
                }
                self.function_depth += 1;
                let outer_loop = std::mem::replace(&mut self.loop_depth, 0);
                self.block(&body.statements);
                self.loop_depth = outer_loop;
                self.function_depth -= 1;
            }
            Stmt::Class {
                name, body, span, ..
            } => {
                if !self.class_names.insert(name.clone()) {
                    self.error(
                        "CTX201",
                        format!("class '{name}' is defined more than once"),
                        "تم تعريف الفئة أكثر من مرة",
                        *span,
                    );
                }
                let mut methods = HashSet::new();
                for statement in &body.statements {
                    let Stmt::Func {
                        name: method,
                        params,
                        body,
                        span,
                        ..
                    } = statement
                    else {
                        self.error(
                            "CTX204",
                            "class bodies may only contain methods",
                            "جسم الفئة يمكن أن يحتوي على دوال فقط",
                            *span,
                        );
                        continue;
                    };
                    if !methods.insert(method.clone()) {
                        self.error(
                            "CTX201",
                            format!("method '{method}' is defined more than once"),
                            "تم تعريف الدالة أكثر من مرة",
                            *span,
                        );
                    }
                    let mut seen = HashSet::new();
                    for param in params {
                        if param == "me" {
                            self.error(
                                "CTX201",
                                "method parameter cannot be named 'me'",
                                "لا يمكن تسمية معامل الدالة 'me'",
                                *span,
                            );
                        }
                        if !seen.insert(param) {
                            self.error(
                                "CTX201",
                                format!("parameter '{param}' is duplicated"),
                                "تم تكرار اسم المعامل",
                                *span,
                            );
                        }
                    }
                    self.function_depth += 1;
                    let outer_loop = std::mem::replace(&mut self.loop_depth, 0);
                    self.block(&body.statements);
                    self.loop_depth = outer_loop;
                    self.function_depth -= 1;
                }
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (_, body) in branches {
                    self.block(&body.statements);
                }
                if let Some(body) = else_body {
                    self.block(&body.statements);
                }
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } | Stmt::For { body, .. } => {
                self.loop_depth += 1;
                self.loop_body(body);
                self.loop_depth -= 1;
            }
            Stmt::Break { span } | Stmt::Continue { span } => {
                if self.loop_depth == 0 {
                    self.error(
                        "CTX202",
                        "break/continue outside a loop",
                        "break/continue خارج حلقة",
                        *span,
                    );
                }
            }
            Stmt::Return { span, .. } => {
                if self.function_depth == 0 {
                    self.error(
                        "CTX203",
                        "return outside a function",
                        "return خارج دالة",
                        *span,
                    );
                }
            }
            Stmt::Try {
                body,
                catch_body,
                else_body,
                finally_body,
                ..
            } => {
                self.block(&body.statements);
                self.block(&catch_body.statements);
                if let Some(block) = else_body {
                    self.block(&block.statements);
                }
                if let Some(block) = finally_body {
                    self.block(&block.statements);
                }
            }
            Stmt::Match {
                arms, else_body, ..
            } => {
                for (_, body) in arms {
                    self.block(&body.statements);
                }
                if let Some(body) = else_body {
                    self.block(&body.statements);
                }
            }
            Stmt::Decorated { target, .. } => self.statement(target),
            Stmt::Assign { .. }
            | Stmt::Unpack { .. }
            | Stmt::Show { .. }
            | Stmt::Input { .. }
            | Stmt::Throw { .. }
            | Stmt::Pass { .. }
            | Stmt::Expr { .. } => {}
        }
    }

    fn loop_body(&mut self, body: &Block) {
        self.block(&body.statements);
    }

    fn collect_block(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.collect_statement(statement);
        }
    }

    fn collect_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Func { name, .. } => {
                self.known.insert(name.clone());
            }
            Stmt::Class { name, body, .. } => {
                self.known.insert(name.clone());
                for statement in &body.statements {
                    if let Stmt::Func { name: method, .. } = statement {
                        self.known.insert(method.clone());
                    }
                }
            }
            Stmt::Assign { target, .. } => {
                if let Expr::Ident(name) = target {
                    self.known.insert(name.clone());
                }
            }
            Stmt::Unpack { targets, .. } => {
                for target in targets {
                    if let Expr::Ident(name) = target {
                        self.known.insert(name.clone());
                    }
                }
            }
            Stmt::Decorated { target, .. } => self.collect_statement(target),
            Stmt::Input { name, .. } => {
                self.known.insert(name.clone());
            }
            Stmt::For { name, body, .. } => {
                self.known.insert(name.clone());
                self.collect_block(&body.statements);
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } => {
                self.collect_block(&body.statements);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (_, body) in branches {
                    self.collect_block(&body.statements);
                }
                if let Some(body) = else_body {
                    self.collect_block(&body.statements);
                }
            }
            Stmt::Try {
                body,
                catch_name,
                catch_body,
                ..
            } => {
                if let Some(name) = catch_name {
                    self.known.insert(name.clone());
                }
                self.collect_block(&body.statements);
                self.collect_block(&catch_body.statements);
            }
            Stmt::Match {
                arms, else_body, ..
            } => {
                for (_, body) in arms {
                    self.collect_block(&body.statements);
                }
                if let Some(body) = else_body {
                    self.collect_block(&body.statements);
                }
            }
            Stmt::Show { .. }
            | Stmt::Return { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Throw { .. }
            | Stmt::Pass { .. }
            | Stmt::Expr { .. } => {}
        }
    }

    fn check_block(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.check_statement(statement);
        }
    }

    fn check_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Show { value, span } => self.check_expr(value, *span),
            Stmt::Assign {
                target,
                value,
                span,
            } => {
                match target {
                    Expr::Ident(_) => {}
                    Expr::Index { object, index, .. } => {
                        self.check_expr(object, *span);
                        self.check_expr(index, *span);
                    }
                    Expr::Member { object, .. } => self.check_expr(object, *span),
                    other => self.check_expr(other, *span),
                }
                self.check_expr(value, *span);
            }
            Stmt::Decorated {
                decorator,
                target,
                span,
            } => {
                self.check_expr(decorator, *span);
                self.check_statement(target);
            }
            Stmt::Unpack {
                targets,
                value,
                span,
            } => {
                for target in targets {
                    self.check_expr(target, *span);
                }
                self.check_expr(value, *span);
            }
            Stmt::If {
                branches,
                else_body,
                span,
            } => {
                for (condition, body) in branches {
                    self.check_expr(condition, *span);
                    self.check_block(&body.statements);
                }
                if let Some(body) = else_body {
                    self.check_block(&body.statements);
                }
            }
            Stmt::Repeat { count, body, span } => {
                self.check_expr(count, *span);
                self.check_block(&body.statements);
            }
            Stmt::While {
                condition,
                body,
                span,
            } => {
                self.check_expr(condition, *span);
                self.check_block(&body.statements);
            }
            Stmt::For {
                iterable,
                body,
                span,
                ..
            } => {
                self.check_expr(iterable, *span);
                self.check_block(&body.statements);
            }
            Stmt::Func { params, body, .. } => {
                let saved = self.known.clone();
                self.known.extend(
                    params
                        .iter()
                        .map(|param| param.strip_prefix('*').unwrap_or(param).to_string()),
                );
                collect_local_names(&body.statements, &mut self.known);
                self.check_block(&body.statements);
                self.known = saved;
            }
            Stmt::Class { body, .. } => {
                for statement in &body.statements {
                    if let Stmt::Func { params, body, .. } = statement {
                        let saved = self.known.clone();
                        self.known.insert("me".to_string());
                        self.known.extend(
                            params
                                .iter()
                                .map(|param| param.strip_prefix('*').unwrap_or(param).to_string()),
                        );
                        collect_local_names(&body.statements, &mut self.known);
                        self.check_block(&body.statements);
                        self.known = saved;
                    }
                }
            }
            Stmt::Return { value, span } => {
                if let Some(value) = value {
                    self.check_expr(value, *span);
                }
            }
            Stmt::Try {
                body,
                catch_body,
                else_body,
                finally_body,
                ..
            } => {
                self.check_block(&body.statements);
                self.check_block(&catch_body.statements);
                if let Some(block) = else_body {
                    self.check_block(&block.statements);
                }
                if let Some(block) = finally_body {
                    self.check_block(&block.statements);
                }
            }
            Stmt::Throw { value, span } => self.check_expr(value, *span),
            Stmt::Match {
                subject,
                arms,
                else_body,
                span,
            } => {
                self.check_expr(subject, *span);
                for (_, body) in arms {
                    self.check_block(&body.statements);
                }
                if let Some(body) = else_body {
                    self.check_block(&body.statements);
                }
            }
            Stmt::Expr { expr, span } => self.check_expr(expr, *span),
            Stmt::Input { .. } | Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Pass { .. } => {
            }
        }
    }

    fn check_expr(&mut self, expr: &Expr, fallback: Span) {
        match expr {
            Expr::Ident(name) => {
                if !self.known.contains(name) {
                    let message = match closest_name(name, &self.known) {
                        Some(candidate) => {
                            format!("undefined name '{name}'; did you mean '{candidate}'?")
                        }
                        None => format!("undefined name '{name}'"),
                    };
                    let span = self.narrow_ident_span(fallback, name);
                    self.error("CTX003", message, "اسم غير معرّف", span);
                }
            }
            Expr::List(items) => {
                for item in items {
                    self.check_expr(item, fallback);
                }
            }
            Expr::Dict(pairs) => {
                for (key, value) in pairs {
                    self.check_expr(key, fallback);
                    self.check_expr(value, fallback);
                }
            }
            Expr::Unary { operand, span, .. } => self.check_expr(operand, *span),
            Expr::Lambda {
                params, body, span, ..
            } => {
                let saved = self.known.clone();
                let saved_depth = self.function_depth;
                self.known.extend(
                    params
                        .iter()
                        .map(|param| param.strip_prefix('*').unwrap_or(param).to_string()),
                );
                collect_local_names(&body.statements, &mut self.known);
                self.function_depth += 1;
                self.check_block(&body.statements);
                self.function_depth = saved_depth;
                self.known = saved;
                let _ = span;
            }
            Expr::Await { value, span } => self.check_expr(value, *span),
            Expr::Binary {
                left, right, span, ..
            } => {
                self.check_expr(left, *span);
                self.check_expr(right, *span);
            }
            Expr::Chain { operands, span, .. } => {
                for operand in operands {
                    self.check_expr(operand, *span);
                }
            }
            Expr::Call { callee, args, span } => {
                self.check_expr(callee, *span);
                for arg in args {
                    self.check_expr(arg, *span);
                }
            }
            Expr::Member { object, span, .. } => self.check_expr(object, *span),
            Expr::MethodCall {
                object, args, span, ..
            } => {
                self.check_expr(object, *span);
                for arg in args {
                    self.check_expr(arg, *span);
                }
            }
            Expr::Index {
                object,
                index,
                span,
                ..
            } => {
                self.check_expr(object, *span);
                self.check_expr(index, *span);
            }
            Expr::Kwarg { value, span, .. } => self.check_expr(value, *span),
            Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null => {}
        }
    }

    fn narrow_ident_span(&self, span: Span, name: &str) -> Span {
        let Some(source) = self.source else {
            return span;
        };
        let start = (span.start as usize).min(source.len());
        let end = (span.end as usize).max(start).min(source.len());
        let Some(text) = source.get(start..end) else {
            return span;
        };
        for (offset, _) in text.match_indices(name) {
            let absolute = start + offset;
            let before_ok = source[..absolute]
                .chars()
                .next_back()
                .is_none_or(|ch| !is_identifier_char(ch));
            let after = absolute + name.len();
            let after_ok = source[after..]
                .chars()
                .next()
                .is_none_or(|ch| !is_identifier_char(ch));
            if before_ok && after_ok {
                return Span {
                    source: span.source,
                    start: absolute as u32,
                    end: after as u32,
                };
            }
        }
        span
    }

    fn error(
        &mut self,
        code: &'static str,
        message_en: impl Into<String>,
        message_ar: impl Into<String>,
        span: Span,
    ) {
        self.diagnostics
            .push(Diagnostic::error(code, message_en, message_ar, span));
    }
}

fn collect_local_names(statements: &[Stmt], names: &mut HashSet<String>) {
    for statement in statements {
        match statement {
            Stmt::Assign {
                target: Expr::Ident(name),
                ..
            }
            | Stmt::Input { name, .. } => {
                names.insert(name.clone());
            }
            Stmt::Unpack { targets, .. } => {
                for target in targets {
                    if let Expr::Ident(name) = target {
                        names.insert(name.clone());
                    }
                }
            }
            Stmt::For { name, body, .. } => {
                names.insert(name.clone());
                collect_local_names(&body.statements, names);
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } => {
                collect_local_names(&body.statements, names);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (_, block) in branches {
                    collect_local_names(&block.statements, names);
                }
                if let Some(block) = else_body {
                    collect_local_names(&block.statements, names);
                }
            }
            Stmt::Try {
                body,
                catch_name,
                catch_body,
                ..
            } => {
                if let Some(name) = catch_name {
                    names.insert(name.clone());
                }
                collect_local_names(&body.statements, names);
                collect_local_names(&catch_body.statements, names);
            }
            Stmt::Match {
                arms, else_body, ..
            } => {
                for (_, block) in arms {
                    collect_local_names(&block.statements, names);
                }
                if let Some(block) = else_body {
                    collect_local_names(&block.statements, names);
                }
            }
            Stmt::Func { name, .. } | Stmt::Class { name, .. } => {
                names.insert(name.clone());
            }
            Stmt::Decorated { target, .. } => {
                if let Stmt::Func { name, .. } | Stmt::Class { name, .. } = target.as_ref() {
                    names.insert(name.clone());
                }
            }
            _ => {}
        }
    }
}

fn edit_distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, left_char) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, right_char) in right.iter().enumerate() {
            let cost = usize::from(left_char != *right_char);
            current.push(
                (previous[column + 1] + 1)
                    .min(current[column] + 1)
                    .min(previous[column] + cost),
            );
        }
        previous = current;
    }
    previous[right.len()]
}

fn is_identifier_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

fn closest_name<'a>(name: &str, known: &'a HashSet<String>) -> Option<&'a str> {
    let length = name.chars().count();
    if length < 2 {
        return None;
    }
    let limit = (length / 3).clamp(2, 3).min(length - 1);
    known
        .iter()
        .map(|candidate| (edit_distance(name, candidate), candidate))
        .filter(|(distance, _)| *distance <= limit)
        .min_by_key(|(distance, candidate)| (*distance, candidate.as_str()))
        .map(|(_, candidate)| candidate.as_str())
}
