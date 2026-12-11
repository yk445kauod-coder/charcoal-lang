use std::collections::HashMap;

use epp_syntax::ast::{BinaryOp, Block, Expr, Program, Stmt, UnaryOp};
use epp_syntax::{Diagnostic, Severity, Span};

use crate::module::{FunctionProto, Module};
use crate::op::{Constant, Op};
use crate::verifier::verify;

pub fn compile(program: &Program, name: &str) -> Result<Module, Vec<Diagnostic>> {
    let mut compiler = Compiler::new(program);
    compiler.collect_globals();
    let mut functions = vec![compiler.compile_main()];
    for statement in &program.statements {
        if let Stmt::Func {
            name,
            params,
            body,
            span,
            ..
        } = statement
        {
            functions.push(compiler.compile_function(name, params, body, *span));
        }
    }
    let module = Module {
        name: name.to_string(),
        globals: compiler.globals,
        functions,
        main: 0,
    };
    if compiler.diagnostics.is_empty() {
        verify(&module).map(|()| module)
    } else {
        Err(compiler.diagnostics)
    }
}

struct Compiler<'a> {
    program: &'a Program,
    globals: Vec<String>,
    global_indices: HashMap<String, u32>,
    function_indices: HashMap<String, usize>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Compiler<'a> {
    fn new(program: &'a Program) -> Self {
        let mut function_indices = HashMap::new();
        let mut next = 1usize;
        for statement in &program.statements {
            if let Stmt::Func { name, .. } = statement {
                if !function_indices.contains_key(name) {
                    function_indices.insert(name.clone(), next);
                    next += 1;
                }
            }
        }
        Self {
            program,
            globals: Vec::new(),
            global_indices: HashMap::new(),
            function_indices,
            diagnostics: Vec::new(),
        }
    }

    fn collect_globals(&mut self) {
        let names: Vec<String> = self
            .program
            .statements
            .iter()
            .filter_map(|statement| match statement {
                Stmt::Assign {
                    target: Expr::Ident(name),
                    ..
                }
                | Stmt::Input { name, .. }
                | Stmt::Func { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        for name in names {
            self.ensure_global(&name);
        }
    }

    fn ensure_global(&mut self, name: &str) -> u32 {
        if let Some(index) = self.global_indices.get(name) {
            return *index;
        }
        let index = self.globals.len() as u32;
        self.globals.push(name.to_string());
        self.global_indices.insert(name.to_string(), index);
        index
    }

    fn compile_main(&mut self) -> FunctionProto {
        let statements = self.program.statements.clone();
        let mut ctx = FnCtx::new("main", 0);
        for statement in &statements {
            self.statement(statement, &mut ctx, true);
        }
        if !matches!(ctx.code.last(), Some(Op::Return)) {
            ctx.emit(Op::Null);
            ctx.emit(Op::Return);
        }
        ctx.finish()
    }

    fn compile_function(
        &mut self,
        name: &str,
        params: &[String],
        body: &Block,
        span: Span,
    ) -> FunctionProto {
        let mut ctx = FnCtx::new(name, params.len().min(255) as u8);
        for param in params {
            ctx.declare_local(param);
        }
        if params.len() > 255 {
            self.diagnostics.push(Diagnostic::error(
                "EPP204",
                "too many function parameters",
                "عدد معاملات الدالة كبير جدًا",
                span,
            ));
        }
        for statement in &body.statements {
            self.statement(statement, &mut ctx, false);
        }
        if !matches!(ctx.code.last(), Some(Op::Return)) {
            ctx.emit(Op::Null);
            ctx.emit(Op::Return);
        }
        ctx.finish()
    }

    fn statement(&mut self, statement: &Stmt, ctx: &mut FnCtx, top: bool) {
        match statement {
            Stmt::Show { value, .. } => {
                self.expr(value, ctx);
                ctx.emit(Op::Show);
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(value, ctx);
                if let Expr::Ident(name) = target {
                    if top {
                        let index = self.ensure_global(name);
                        ctx.emit(Op::SetGlobal(index));
                    } else {
                        let local = ctx.ensure_local(name);
                        ctx.emit(Op::SetLocal(local));
                    }
                } else {
                    ctx.emit(Op::Pop);
                }
            }
            Stmt::Input { name, .. } => {
                ctx.emit(Op::Input);
                if top {
                    let index = self.ensure_global(name);
                    ctx.emit(Op::SetGlobal(index));
                } else {
                    let local = ctx.ensure_local(name);
                    ctx.emit(Op::SetLocal(local));
                }
            }
            Stmt::Func { name, span, .. } => {
                if top {
                    if let Some(index) = self.function_indices.get(name).copied() {
                        ctx.emit(Op::MakeFunction(index as u32));
                        let global = self.ensure_global(name);
                        ctx.emit(Op::SetGlobal(global));
                    }
                } else {
                    self.diagnostics.push(Diagnostic::error(
                        "EPP204",
                        "nested functions are not supported in M1a",
                        "الدوال المتداخلة غير مدعومة في M1a",
                        *span,
                    ));
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    self.expr(value, ctx);
                } else {
                    ctx.emit(Op::Null);
                }
                ctx.emit(Op::Return);
            }
            Stmt::Expr { expr, .. } => {
                self.expr(expr, ctx);
                ctx.emit(Op::Pop);
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::If { .. } | Stmt::Repeat { .. } | Stmt::While { .. } | Stmt::For { .. } => {
                self.diagnostics.push(Diagnostic {
                    code: "EPP204",
                    severity: Severity::Error,
                    message_en: "control flow is compiled in the next task".into(),
                    message_ar: "سيتم تجميع التحكم في المهمة التالية".into(),
                    span: Span {
                        source: 0,
                        start: 0,
                        end: 0,
                    },
                    hint: None,
                });
            }
        }
    }

    fn expr(&mut self, expr: &Expr, ctx: &mut FnCtx) {
        match expr {
            Expr::Int(value) => {
                let index = ctx.constant(Constant::Int(*value));
                ctx.emit(Op::Const(index));
            }
            Expr::Float(value) => {
                let index = ctx.constant(Constant::Float(*value));
                ctx.emit(Op::Const(index));
            }
            Expr::Str(value) => {
                let index = ctx.constant(Constant::Str(value.clone()));
                ctx.emit(Op::Const(index));
            }
            Expr::Bool(true) => ctx.emit(Op::True),
            Expr::Bool(false) => ctx.emit(Op::False),
            Expr::Null => ctx.emit(Op::Null),
            Expr::Ident(name) => {
                if let Some(local) = ctx.local(name) {
                    ctx.emit(Op::GetLocal(local));
                } else {
                    let global = self.ensure_global(name);
                    ctx.emit(Op::GetGlobal(global));
                }
            }
            Expr::List(items) => {
                for item in items {
                    self.expr(item, ctx);
                }
                ctx.emit(Op::MakeList(items.len() as u16));
            }
            Expr::Dict(entries) => {
                for (key, value) in entries {
                    self.expr(key, ctx);
                    self.expr(value, ctx);
                }
                ctx.emit(Op::MakeDict(entries.len() as u16));
            }
            Expr::Unary { op, operand, .. } => {
                self.expr(operand, ctx);
                ctx.emit(match op {
                    UnaryOp::Neg => Op::Neg,
                    UnaryOp::Not => Op::Not,
                });
            }
            Expr::Binary {
                op: BinaryOp::And,
                left,
                right,
                ..
            } => {
                self.expr(left, ctx);
                ctx.emit(Op::Dup);
                let jump = ctx.emit_placeholder(Op::JumpIfFalse(0));
                ctx.emit(Op::Pop);
                self.expr(right, ctx);
                ctx.patch(jump, ctx.code.len() as u32);
            }
            Expr::Binary {
                op: BinaryOp::Or,
                left,
                right,
                ..
            } => {
                self.expr(left, ctx);
                ctx.emit(Op::Dup);
                let jump = ctx.emit_placeholder(Op::JumpIfTrue(0));
                ctx.emit(Op::Pop);
                self.expr(right, ctx);
                ctx.patch(jump, ctx.code.len() as u32);
            }
            Expr::Binary {
                op, left, right, ..
            } => {
                self.expr(left, ctx);
                self.expr(right, ctx);
                ctx.emit(binary_op(*op));
            }
            Expr::Call { callee, args, .. } => {
                self.expr(callee, ctx);
                for arg in args {
                    self.expr(arg, ctx);
                }
                if args.len() > 255 {
                    self.diagnostics.push(Diagnostic {
                        code: "EPP204",
                        severity: Severity::Error,
                        message_en: "too many call arguments".into(),
                        message_ar: "عدد الوسائط كبير جدًا".into(),
                        span: Span {
                            source: 0,
                            start: 0,
                            end: 0,
                        },
                        hint: None,
                    });
                }
                ctx.emit(Op::Call(args.len().min(255) as u8));
            }
            Expr::Member { object, name, .. } => {
                self.expr(object, ctx);
                let index = ctx.constant(Constant::Str(name.clone()));
                ctx.emit(Op::GetProp(index));
            }
            Expr::Index { object, index, .. } => {
                self.expr(object, ctx);
                self.expr(index, ctx);
                ctx.emit(Op::Index);
            }
        }
    }
}

fn binary_op(op: BinaryOp) -> Op {
    match op {
        BinaryOp::Add => Op::Add,
        BinaryOp::Sub => Op::Sub,
        BinaryOp::Mul => Op::Mul,
        BinaryOp::Div => Op::Div,
        BinaryOp::FloorDiv => Op::FloorDiv,
        BinaryOp::Mod => Op::Mod,
        BinaryOp::Pow => Op::Pow,
        BinaryOp::Eq => Op::Eq,
        BinaryOp::Ne => Op::Ne,
        BinaryOp::Lt => Op::Lt,
        BinaryOp::Le => Op::Le,
        BinaryOp::Gt => Op::Gt,
        BinaryOp::Ge => Op::Ge,
        BinaryOp::And | BinaryOp::Or => unreachable!("short-circuit handled above"),
    }
}

struct FnCtx {
    name: String,
    arity: u8,
    locals: HashMap<String, u16>,
    constants: Vec<Constant>,
    code: Vec<Op>,
    lines: Vec<u32>,
    line: u32,
}

impl FnCtx {
    fn new(name: &str, arity: u8) -> Self {
        Self {
            name: name.to_string(),
            arity,
            locals: HashMap::new(),
            constants: Vec::new(),
            code: Vec::new(),
            lines: Vec::new(),
            line: 1,
        }
    }

    fn emit(&mut self, op: Op) {
        self.code.push(op);
        self.lines.push(self.line);
    }

    fn emit_placeholder(&mut self, op: Op) -> usize {
        let index = self.code.len();
        self.emit(op);
        index
    }

    fn patch(&mut self, index: usize, target: u32) {
        self.code[index] = match self.code[index] {
            Op::Jump(_) => Op::Jump(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::JumpIfTrue(_) => Op::JumpIfTrue(target),
            _ => self.code[index],
        };
    }

    fn constant(&mut self, constant: Constant) -> u32 {
        let index = self.constants.len() as u32;
        self.constants.push(constant);
        index
    }

    fn local(&self, name: &str) -> Option<u16> {
        self.locals.get(name).copied()
    }

    fn declare_local(&mut self, name: &str) -> u16 {
        if let Some(index) = self.local(name) {
            return index;
        }
        let index = self.locals.len() as u16;
        self.locals.insert(name.to_string(), index);
        index
    }

    fn ensure_local(&mut self, name: &str) -> u16 {
        self.declare_local(name)
    }

    fn finish(self) -> FunctionProto {
        FunctionProto {
            name: self.name,
            arity: self.arity,
            locals: self.locals.len() as u16,
            constants: self.constants,
            code: self.code,
            lines: self.lines,
        }
    }
}
