use std::collections::HashSet;

use charcoal_syntax::ast::{Block, Program, Stmt};
use charcoal_syntax::{Diagnostic, Span};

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
    };
    resolver.block(&program.statements);
    ResolveOutput {
        diagnostics: resolver.diagnostics,
    }
}

struct Resolver {
    diagnostics: Vec<Diagnostic>,
    function_names: HashSet<String>,
    class_names: HashSet<String>,
    function_depth: usize,
    loop_depth: usize,
}

impl Resolver {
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
                if self.function_depth > 0 {
                    self.error(
                        "CHC204",
                        "nested functions are not supported in M1a",
                        "الدوال المتداخلة غير مدعومة في M1a",
                        *span,
                    );
                } else if !self.function_names.insert(name.clone()) {
                    self.error(
                        "CHC201",
                        format!("function '{name}' is defined more than once"),
                        "تم تعريف الدالة أكثر من مرة",
                        *span,
                    );
                }
                let mut seen = HashSet::new();
                for param in params {
                    if !seen.insert(param) {
                        self.error(
                            "CHC201",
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
                        "CHC201",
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
                            "CHC204",
                            "class bodies may only contain methods",
                            "جسم الفئة يمكن أن يحتوي على دوال فقط",
                            *span,
                        );
                        continue;
                    };
                    if !methods.insert(method.clone()) {
                        self.error(
                            "CHC201",
                            format!("method '{method}' is defined more than once"),
                            "تم تعريف الدالة أكثر من مرة",
                            *span,
                        );
                    }
                    let mut seen = HashSet::new();
                    for param in params {
                        if param == "me" {
                            self.error(
                                "CHC201",
                                "method parameter cannot be named 'me'",
                                "لا يمكن تسمية معامل الدالة 'me'",
                                *span,
                            );
                        }
                        if !seen.insert(param) {
                            self.error(
                                "CHC201",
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
                        "CHC202",
                        "break/continue outside a loop",
                        "break/continue خارج حلقة",
                        *span,
                    );
                }
            }
            Stmt::Return { span, .. } => {
                if self.function_depth == 0 {
                    self.error(
                        "CHC203",
                        "return outside a function",
                        "return خارج دالة",
                        *span,
                    );
                }
            }
            Stmt::Try {
                body, catch_body, ..
            } => {
                self.block(&body.statements);
                self.block(&catch_body.statements);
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
            Stmt::Assign { .. }
            | Stmt::Show { .. }
            | Stmt::Input { .. }
            | Stmt::Throw { .. }
            | Stmt::Expr { .. } => {}
        }
    }

    fn loop_body(&mut self, body: &Block) {
        self.block(&body.statements);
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
