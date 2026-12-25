use std::collections::{HashMap, HashSet};

use cortex_syntax::ast::{BinaryOp, Block, Expr, MatchPattern, Program, Stmt, UnaryOp};
use cortex_syntax::{Diagnostic, Severity, Span};

use crate::module::{FunctionProto, Module};
use crate::op::{Constant, Op};
use crate::verifier::verify;

pub fn compile(program: &Program, name: &str) -> Result<Module, Vec<Diagnostic>> {
    compile_inner(program, name, None, false)
}

pub fn compile_with_source(
    program: &Program,
    name: &str,
    source: &str,
) -> Result<Module, Vec<Diagnostic>> {
    compile_inner(program, name, Some(source), false)
}

/// REPL variant: the final expression statement becomes the module's return
/// value instead of being popped, so the host can print it.
pub fn compile_repl(program: &Program, name: &str) -> Result<Module, Vec<Diagnostic>> {
    compile_inner(program, name, None, true)
}

#[derive(Clone, Debug)]
pub struct ReplCompilation {
    pub module: Module,
    pub function_indices: HashMap<String, usize>,
    pub method_indices: HashMap<(String, String), usize>,
}

/// Compiles one REPL snippet against the symbols of a live session.
///
/// Existing functions stay at their indices; redefinitions and new functions
/// are appended. Only the snippet's statements are compiled into the new
/// main, so earlier side effects never run again.
pub fn compile_repl_incremental(
    program: &Program,
    name: &str,
    source: &str,
    base: &Module,
    function_indices: &HashMap<String, usize>,
    method_indices: &HashMap<(String, String), usize>,
) -> Result<ReplCompilation, Vec<Diagnostic>> {
    let mut compiler = Compiler::new_repl(
        program,
        Some(source),
        base,
        function_indices,
        method_indices,
    );
    compiler.collect_globals();
    let main = compiler.compile_main_repl();
    let mut functions = base.functions.clone();
    functions[base.main] = main;
    compiler.compile_definitions(&program.statements, &mut functions);
    functions.extend(compiler.nested_protos);
    let module = Module {
        name: name.to_string(),
        globals: compiler.globals,
        functions,
        main: base.main,
    };
    if !compiler.diagnostics.is_empty() {
        return Err(compiler.diagnostics);
    }
    verify(&module)?;
    Ok(ReplCompilation {
        module,
        function_indices: compiler.function_indices,
        method_indices: compiler.method_indices,
    })
}

fn compile_inner(
    program: &Program,
    name: &str,
    source: Option<&str>,
    repl: bool,
) -> Result<Module, Vec<Diagnostic>> {
    let mut compiler = Compiler::new(program, source);
    compiler.collect_globals();
    let mut functions = vec![if repl {
        compiler.compile_main_repl()
    } else {
        compiler.compile_main()
    }];
    compiler.compile_definitions(&program.statements, &mut functions);
    functions.extend(compiler.nested_protos);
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
    declared_globals: HashSet<String>,
    function_indices: HashMap<String, usize>,
    method_indices: HashMap<(String, String), usize>,
    diagnostics: Vec<Diagnostic>,
    loops: Vec<LoopCtx>,
    next_hidden: usize,
    line_starts: Option<Vec<u32>>,
    handler_depth: usize,
    finally_scopes: Vec<FinallyScope>,
    async_allowed: bool,
    nested_protos: Vec<FunctionProto>,
    first_nested_index: usize,
    nested_depth: usize,
}

struct ClosureContext<'a> {
    captures: &'a [String],
    enclosing: &'a HashSet<String>,
}

struct Signature<'a> {
    params: &'a [String],
    defaults: &'a [Option<Expr>],
}

impl<'a> Compiler<'a> {
    fn new(program: &'a Program, source: Option<&str>) -> Self {
        let line_starts = source.map(|text| {
            let mut starts = vec![0u32];
            for (index, ch) in text.char_indices() {
                if ch == '\n' {
                    starts.push((index + 1) as u32);
                }
            }
            starts
        });
        let mut function_indices = HashMap::new();
        let mut method_indices = HashMap::new();
        let mut diagnostics = Vec::new();
        let mut next = 1usize;
        for statement in &program.statements {
            Self::register_definition(
                statement,
                &mut function_indices,
                &mut method_indices,
                &mut next,
                &mut diagnostics,
            );
        }
        Self {
            program,
            globals: Vec::new(),
            global_indices: HashMap::new(),
            declared_globals: HashSet::new(),
            function_indices,
            method_indices,
            diagnostics,
            loops: Vec::new(),
            next_hidden: 0,
            line_starts,
            handler_depth: 0,
            finally_scopes: Vec::new(),
            async_allowed: true,
            nested_protos: Vec::new(),
            first_nested_index: next,
            nested_depth: 0,
        }
    }

    fn new_repl(
        program: &'a Program,
        source: Option<&str>,
        base: &Module,
        function_indices: &HashMap<String, usize>,
        method_indices: &HashMap<(String, String), usize>,
    ) -> Self {
        let line_starts = source.map(|text| {
            let mut starts = vec![0u32];
            for (index, ch) in text.char_indices() {
                if ch == '\n' {
                    starts.push((index + 1) as u32);
                }
            }
            starts
        });
        let mut globals = base.globals.clone();
        let global_indices: HashMap<String, u32> = globals
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), index as u32))
            .collect();
        let declared_globals: HashSet<String> = globals.iter().cloned().collect();
        let mut function_indices = function_indices.clone();
        let mut method_indices = method_indices.clone();
        let mut next = base.functions.len();
        for statement in &program.statements {
            match statement {
                Stmt::Func { name, .. } => {
                    function_indices.insert(name.clone(), next);
                    next += 1;
                }
                Stmt::Class { name, body, .. } => {
                    for statement in &body.statements {
                        if let Stmt::Func { name: method, .. } = statement {
                            method_indices.insert((name.clone(), method.clone()), next);
                            next += 1;
                        }
                    }
                }
                Stmt::Decorated { target, .. } => match target.as_ref() {
                    Stmt::Func { name, .. } => {
                        function_indices.insert(name.clone(), next);
                        next += 1;
                    }
                    Stmt::Class { name, body, .. } => {
                        for statement in &body.statements {
                            if let Stmt::Func { name: method, .. } = statement {
                                method_indices.insert((name.clone(), method.clone()), next);
                                next += 1;
                            }
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        globals.shrink_to_fit();
        Self {
            program,
            globals,
            global_indices,
            declared_globals,
            function_indices,
            method_indices,
            diagnostics: Vec::new(),
            loops: Vec::new(),
            next_hidden: 0,
            line_starts,
            handler_depth: 0,
            finally_scopes: Vec::new(),
            async_allowed: true,
            nested_protos: Vec::new(),
            first_nested_index: next,
            nested_depth: 0,
        }
    }

    fn location_of(&self, span: Span) -> (u32, u32) {
        let Some(starts) = &self.line_starts else {
            return (1, 1);
        };
        match starts.binary_search(&span.start) {
            Ok(index) => (index as u32 + 1, 1),
            Err(index) if index > 0 => {
                let line_start = starts[index - 1];
                let column = span.start.saturating_sub(line_start) + 1;
                (index as u32, column.min(0x000F_FFFF))
            }
            Err(_) => (1, 1),
        }
    }

    fn set_span(&self, ctx: &mut FnCtx, span: Span) {
        let (line, column) = self.location_of(span);
        ctx.line = line;
        ctx.column = column;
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
                | Stmt::Func { name, .. }
                | Stmt::Class { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        for name in names {
            self.declared_globals.insert(name.clone());
            self.ensure_global(&name);
        }
    }

    fn register_definition(
        statement: &Stmt,
        function_indices: &mut HashMap<String, usize>,
        method_indices: &mut HashMap<(String, String), usize>,
        next: &mut usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        match statement {
            Stmt::Func { name, span, .. } => {
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    function_indices.entry(name.clone())
                {
                    entry.insert(*next);
                    *next += 1;
                } else {
                    diagnostics.push(Diagnostic::error(
                        "CTX204",
                        format!("duplicate function '{name}'"),
                        "دالة مكررة",
                        *span,
                    ));
                }
            }
            Stmt::Class { name, body, .. } => {
                for statement in &body.statements {
                    if let Stmt::Func {
                        name: method, span, ..
                    } = statement
                    {
                        if let std::collections::hash_map::Entry::Vacant(entry) =
                            method_indices.entry((name.clone(), method.clone()))
                        {
                            entry.insert(*next);
                            *next += 1;
                        } else {
                            diagnostics.push(Diagnostic::error(
                                "CTX204",
                                format!("duplicate method '{name}.{method}'"),
                                "دالة مكررة",
                                *span,
                            ));
                        }
                    }
                }
            }
            Stmt::Decorated { target, .. } => Self::register_definition(
                target,
                function_indices,
                method_indices,
                next,
                diagnostics,
            ),
            _ => {}
        }
    }

    fn compile_definitions(&mut self, statements: &[Stmt], functions: &mut Vec<FunctionProto>) {
        for statement in statements {
            match statement {
                Stmt::Func {
                    name,
                    params,
                    defaults,
                    body,
                    is_async,
                    span,
                } => {
                    functions.push(self.compile_function(
                        name,
                        Signature { params, defaults },
                        body,
                        *is_async,
                        *span,
                    ));
                }
                Stmt::Class { name, body, .. } => {
                    for statement in &body.statements {
                        if let Stmt::Func {
                            name: method,
                            params,
                            defaults,
                            body,
                            is_async,
                            span,
                        } = statement
                        {
                            functions.push(self.compile_method(
                                name,
                                method,
                                Signature { params, defaults },
                                body,
                                *is_async,
                                *span,
                            ));
                        }
                    }
                }
                Stmt::Decorated { target, .. } => {
                    self.compile_definitions(std::slice::from_ref(target), functions);
                }
                _ => {}
            }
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

    fn emit_unpack_value(&mut self, ctx: &mut FnCtx, top: bool, index: u32, position: usize) {
        if top {
            ctx.emit(Op::GetGlobal(index));
        } else {
            ctx.emit(Op::GetLocal(index as u16));
        }
        let position = ctx.constant(Constant::Int(position as i64));
        ctx.emit(Op::Const(position));
        ctx.emit(Op::Index);
    }

    fn assign_target(&mut self, target: &Expr, ctx: &mut FnCtx, top: bool) {
        match target {
            Expr::Ident(name) => {
                if top || (self.declared_globals.contains(name) && !ctx.params.contains(name)) {
                    let index = self.ensure_global(name);
                    ctx.emit(Op::SetGlobal(index));
                } else {
                    let local = ctx.ensure_local(name);
                    ctx.emit(Op::SetLocal(local));
                }
            }
            Expr::Index { object, index, .. } => {
                self.expr(object, ctx);
                self.expr(index, ctx);
                ctx.emit(Op::SetIndex);
            }
            Expr::Member { object, name, .. } => {
                self.expr(object, ctx);
                let index = ctx.constant(Constant::Str(name.clone()));
                ctx.emit(Op::SetProp(index));
            }
            _ => {
                ctx.emit(Op::Pop);
            }
        }
    }

    fn compile_defaults(
        &mut self,
        defaults: &[Option<Expr>],
        params: &[String],
        span: Span,
    ) -> Vec<Option<Constant>> {
        let mut out = Vec::with_capacity(params.len());
        let mut seen_default = false;
        for (index, param) in params.iter().enumerate() {
            let default = defaults.get(index).and_then(Option::as_ref);
            let trailing_variadic = index + 1 == params.len() && param.starts_with('*');
            if default.is_some() {
                seen_default = true;
            } else if seen_default && !trailing_variadic {
                self.diagnostics.push(Diagnostic::error(
                    "CTX204",
                    "default parameters must be trailing",
                    "المعاملات ذات القيم الافتراضية يجب أن تكون في النهاية",
                    span,
                ));
            }
            out.push(match default {
                Some(expr) => match constant_expr(expr) {
                    Some(value) => Some(value),
                    None => {
                        self.diagnostics.push(Diagnostic::error(
                            "CTX204",
                            "default parameter values must be literal constants",
                            "القيم الافتراضية للمعاملات يجب أن تكون ثوابت حرفية",
                            span,
                        ));
                        None
                    }
                },
                None => None,
            });
        }
        out
    }

    fn compile_main(&mut self) -> FunctionProto {
        self.compile_main_inner(false)
    }

    fn compile_main_repl(&mut self) -> FunctionProto {
        self.compile_main_inner(true)
    }

    fn compile_main_inner(&mut self, repl: bool) -> FunctionProto {
        let statements = self.program.statements.clone();
        self.async_allowed = true;
        let mut ctx = FnCtx::new("main", 0);
        for (index, statement) in statements.iter().enumerate() {
            if repl
                && index + 1 == statements.len()
                && let Stmt::Expr { expr, .. } = statement
            {
                self.expr(expr, &mut ctx);
                ctx.emit(Op::Return);
                return ctx.finish();
            }
            self.statement(statement, &mut ctx, true);
        }
        ctx.set_location(0, 0);
        ctx.emit(Op::Null);
        ctx.emit(Op::Return);
        ctx.finish()
    }

    fn compile_function(
        &mut self,
        name: &str,
        signature: Signature<'_>,
        body: &Block,
        is_async: bool,
        span: Span,
    ) -> FunctionProto {
        let Signature { params, defaults } = signature;
        let defaults = self.compile_defaults(defaults, params, span);
        let (params, variadic) = normalize_params(params);
        let params = params.as_slice();
        let mut ctx = FnCtx::new(name, params.len().min(255) as u8);
        ctx.variadic = variadic;
        ctx.defaults = defaults;
        ctx.param_names = params.to_vec();
        for param in params {
            ctx.declare_local(param);
        }
        if params.len() > 255 {
            self.diagnostics.push(Diagnostic::error(
                "CTX204",
                "too many function parameters",
                "عدد معاملات الدالة كبير جدًا",
                span,
            ));
        }
        let all_locals = collect_all_locals(params, body);
        let captured = captured_locals(body, &all_locals);
        self.prepare_cells(&mut ctx, params, &all_locals, &captured, &HashSet::new());
        let saved = self.async_allowed;
        self.async_allowed = is_async;
        for statement in &body.statements {
            self.statement(statement, &mut ctx, false);
        }
        self.async_allowed = saved;
        ctx.set_location(0, 0);
        ctx.emit(Op::Null);
        ctx.emit(Op::Return);
        ctx.finish()
    }

    fn compile_method(
        &mut self,
        class_name: &str,
        name: &str,
        signature: Signature<'_>,
        body: &Block,
        is_async: bool,
        span: Span,
    ) -> FunctionProto {
        let Signature { params, defaults } = signature;
        let defaults = self.compile_defaults(defaults, params, span);
        let (params, variadic) = normalize_params(params);
        let params = params.as_slice();
        let mut ctx = FnCtx::new(name, params.len().min(255) as u8);
        ctx.variadic = variadic;
        ctx.defaults = defaults;
        ctx.param_names = params.to_vec();
        ctx.declare_local("me");
        for param in params {
            if param == "me" {
                self.diagnostics.push(Diagnostic::error(
                    "CTX201",
                    "method parameter cannot be named 'me'",
                    "لا يمكن تسمية معامل الدالة 'me'",
                    span,
                ));
            }
            ctx.declare_local(param);
        }
        if params.len() > 255 {
            self.diagnostics.push(Diagnostic::error(
                "CTX204",
                format!("too many parameters in method '{class_name}.{name}'"),
                "عدد معاملات الدالة كبير جدًا",
                span,
            ));
        }
        let mut all_locals = collect_all_locals(params, body);
        all_locals.insert("me".to_string());
        let captured = captured_locals(body, &all_locals);
        self.prepare_cells(&mut ctx, params, &all_locals, &captured, &HashSet::new());
        let saved = self.async_allowed;
        self.async_allowed = is_async;
        for statement in &body.statements {
            self.statement(statement, &mut ctx, false);
        }
        self.async_allowed = saved;
        ctx.set_location(0, 0);
        ctx.emit(Op::Null);
        ctx.emit(Op::Return);
        ctx.finish()
    }

    fn prepare_cells(
        &self,
        ctx: &mut FnCtx,
        params: &[String],
        all_locals: &HashSet<String>,
        captured: &HashSet<String>,
        already_cells: &HashSet<String>,
    ) {
        ctx.all_locals = all_locals.clone();
        ctx.params = params.iter().cloned().collect();
        for param in params {
            if captured.contains(param)
                && let Some(index) = ctx.local(param)
            {
                ctx.emit(Op::MakeCell(index));
            }
        }
        let mut names: Vec<&String> = captured.iter().collect();
        names.sort();
        for name in names {
            if params.iter().any(|param| param == name) || already_cells.contains(name) {
                continue;
            }
            let index = ctx.declare_local(name);
            ctx.emit(Op::MakeCell(index));
        }
    }

    fn compile_nested_function(
        &mut self,
        name: &str,
        signature: Signature<'_>,
        body: &Block,
        is_async: bool,
        span: Span,
        context: ClosureContext<'_>,
    ) -> u32 {
        let Signature { params, defaults } = signature;
        let defaults = self.compile_defaults(defaults, params, span);
        let (params, variadic) = normalize_params(params);
        let params = params.as_slice();
        let mut ctx = FnCtx::new(name, params.len().min(255) as u8);
        ctx.variadic = variadic;
        ctx.defaults = defaults;
        for param in params {
            ctx.declare_local(param);
        }
        for capture in context.captures {
            ctx.declare_local(capture);
        }
        if params.len() > 255 {
            self.diagnostics.push(Diagnostic::error(
                "CTX204",
                "too many function parameters",
                "عدد معاملات الدالة كبير جدًا",
                span,
            ));
        }
        let mut all_locals = collect_all_locals(params, body);
        all_locals.extend(context.captures.iter().cloned());
        all_locals.extend(context.enclosing.iter().cloned());
        let captured = captured_locals(body, &all_locals);
        let already: HashSet<String> = context.captures.iter().cloned().collect();
        self.prepare_cells(&mut ctx, params, &all_locals, &captured, &already);
        let saved = self.async_allowed;
        self.async_allowed = is_async;
        self.nested_depth += 1;
        let outer_loops = std::mem::take(&mut self.loops);
        let outer_finallys = std::mem::take(&mut self.finally_scopes);
        let outer_handlers = std::mem::replace(&mut self.handler_depth, 0);
        for statement in &body.statements {
            self.statement(statement, &mut ctx, false);
        }
        self.loops = outer_loops;
        self.finally_scopes = outer_finallys;
        self.handler_depth = outer_handlers;
        self.nested_depth -= 1;
        self.async_allowed = saved;
        ctx.set_location(0, 0);
        ctx.emit(Op::Null);
        ctx.emit(Op::Return);
        let proto = ctx.finish();
        let index = self.first_nested_index + self.nested_protos.len();
        self.nested_protos.push(proto);
        index as u32
    }

    fn compile_closure_statement(
        &mut self,
        name: &str,
        signature: Signature<'_>,
        body: &Block,
        is_async: bool,
        span: Span,
        ctx: &mut FnCtx,
    ) {
        let Signature { params, defaults } = signature;
        let captures = closure_captures(params, body, &ctx.all_locals);
        for capture in &captures {
            match ctx.local(capture) {
                Some(index) => ctx.emit(Op::GetCell(index)),
                None => {
                    self.diagnostics.push(Diagnostic::error(
                        "CTX204",
                        format!("cannot capture '{capture}'"),
                        "تعذر التقاط المتغير",
                        span,
                    ));
                    ctx.emit(Op::Null);
                }
            }
        }
        let proto = self.compile_nested_function(
            name,
            Signature { params, defaults },
            body,
            is_async,
            span,
            ClosureContext {
                captures: &captures,
                enclosing: &ctx.all_locals,
            },
        );
        if is_async {
            ctx.emit(Op::MakeAsyncClosure(proto, captures.len() as u16));
        } else {
            ctx.emit(Op::MakeClosure(proto, captures.len() as u16));
        }
        let local = ctx.ensure_local(name);
        ctx.emit(Op::SetLocal(local));
    }

    fn statement(&mut self, statement: &Stmt, ctx: &mut FnCtx, top: bool) {
        self.set_span(ctx, statement_span(statement));
        match statement {
            Stmt::Show { value, .. } => {
                self.expr(value, ctx);
                ctx.emit(Op::Show);
            }
            Stmt::Pass { .. } => {}
            Stmt::Assign { target, value, .. } => match target {
                Expr::Ident(name) => {
                    self.expr(value, ctx);
                    if top || (self.declared_globals.contains(name) && !ctx.params.contains(name)) {
                        let index = self.ensure_global(name);
                        ctx.emit(Op::SetGlobal(index));
                    } else {
                        let local = ctx.ensure_local(name);
                        ctx.emit(Op::SetLocal(local));
                    }
                }
                Expr::Index { object, index, .. } => {
                    self.expr(object, ctx);
                    self.expr(index, ctx);
                    self.expr(value, ctx);
                    ctx.emit(Op::SetIndex);
                }
                Expr::Member { object, name, .. } => {
                    self.expr(object, ctx);
                    self.expr(value, ctx);
                    let index = ctx.constant(Constant::Str(name.clone()));
                    ctx.emit(Op::SetProp(index));
                }
                _ => {
                    self.expr(value, ctx);
                    ctx.emit(Op::Pop);
                }
            },
            Stmt::Unpack { targets, value, .. } => {
                self.expr(value, ctx);
                let temp = format!("__unpack_{}", self.next_hidden);
                self.next_hidden += 1;
                let temp_index = if top {
                    self.ensure_global(&temp)
                } else {
                    ctx.ensure_local(&temp) as u32
                };
                if top {
                    ctx.emit(Op::SetGlobal(temp_index));
                    ctx.emit(Op::GetGlobal(temp_index));
                } else {
                    ctx.emit(Op::SetLocal(temp_index as u16));
                    ctx.emit(Op::GetLocal(temp_index as u16));
                }
                ctx.emit(Op::UnpackCheck(targets.len() as u16));
                ctx.emit(Op::Pop);
                for (position, target) in targets.iter().enumerate() {
                    match target {
                        Expr::Ident(_) => {
                            self.emit_unpack_value(ctx, top, temp_index, position);
                            self.assign_target(target, ctx, top);
                        }
                        Expr::Index { object, index, .. } => {
                            self.expr(object, ctx);
                            self.expr(index, ctx);
                            self.emit_unpack_value(ctx, top, temp_index, position);
                            ctx.emit(Op::SetIndex);
                        }
                        Expr::Member { object, name, .. } => {
                            self.expr(object, ctx);
                            self.emit_unpack_value(ctx, top, temp_index, position);
                            let index = ctx.constant(Constant::Str(name.clone()));
                            ctx.emit(Op::SetProp(index));
                        }
                        _ => {
                            self.emit_unpack_value(ctx, top, temp_index, position);
                            ctx.emit(Op::Pop);
                        }
                    }
                }
            }
            Stmt::Decorated {
                decorator, target, ..
            } => {
                self.statement(target, ctx, top);
                let name = decorated_name(target);
                if let Some(name) = name {
                    self.expr(decorator, ctx);
                    if top {
                        let global = self.ensure_global(name);
                        ctx.emit(Op::GetGlobal(global));
                        ctx.emit(Op::Call(1));
                        ctx.emit(Op::SetGlobal(global));
                    } else {
                        let local = ctx.ensure_local(name);
                        ctx.emit(Op::GetLocal(local));
                        ctx.emit(Op::Call(1));
                        ctx.emit(Op::SetLocal(local));
                    }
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
            Stmt::Func {
                name,
                params,
                defaults,
                body,
                is_async,
                span,
            } => {
                if top {
                    if let Some(index) = self.function_indices.get(name).copied() {
                        if *is_async {
                            ctx.emit(Op::MakeAsyncFunction(index as u32));
                        } else {
                            ctx.emit(Op::MakeFunction(index as u32));
                        }
                        let global = self.ensure_global(name);
                        ctx.emit(Op::SetGlobal(global));
                    } else {
                        self.diagnostics.push(Diagnostic::error(
                            "CTX204",
                            "a function can only be declared at the top level or directly inside a function, not in a loop or conditional body; define it outside and pass the value in",
                            "لا يمكن تعريف الدالة داخل حلقة أو جسم شرط؛ عرّفها خارجًا ومرّر القيمة كوسيط",
                            *span,
                        ));
                    }
                } else if self.nested_depth >= 64 {
                    self.diagnostics.push(Diagnostic::error(
                        "CTX204",
                        "functions are nested too deeply",
                        "الدوال المتداخلة أعمق من الحد المسموح",
                        *span,
                    ));
                } else {
                    self.compile_closure_statement(
                        name,
                        Signature { params, defaults },
                        body,
                        *is_async,
                        *span,
                        ctx,
                    );
                }
            }
            Stmt::Class {
                name,
                base,
                body,
                span,
            } => {
                let declared_at_top = self
                    .program
                    .statements
                    .iter()
                    .any(|statement| declares_class(statement, name));
                if !top || !declared_at_top {
                    self.diagnostics.push(Diagnostic::error(
                        "CTX204",
                        "classes must be declared at the top level",
                        "يجب تعريف الفئات في المستوى الأعلى",
                        *span,
                    ));
                    return;
                }
                if let Some(base) = base {
                    self.expr(&Expr::Ident(base.clone()), ctx);
                } else {
                    ctx.emit(Op::Null);
                }
                let mut method_count = 0u16;
                for statement in &body.statements {
                    let Stmt::Func {
                        name: method,
                        is_async,
                        ..
                    } = statement
                    else {
                        self.diagnostics.push(Diagnostic::error(
                            "CTX204",
                            "class bodies may only contain methods",
                            "جسم الفئة يمكن أن يحتوي على دوال فقط",
                            *span,
                        ));
                        continue;
                    };
                    let Some(index) = self
                        .method_indices
                        .get(&(name.clone(), method.clone()))
                        .copied()
                    else {
                        self.diagnostics.push(Diagnostic::error(
                            "CTX204",
                            "classes must be declared at the top level",
                            "يجب تعريف الفئات في المستوى الأعلى",
                            *span,
                        ));
                        continue;
                    };
                    let method_name = ctx.constant(Constant::Str(method.clone()));
                    ctx.emit(Op::Const(method_name));
                    if *is_async {
                        ctx.emit(Op::MakeAsyncFunction(index as u32));
                    } else {
                        ctx.emit(Op::MakeFunction(index as u32));
                    }
                    method_count += 1;
                }
                let class_name = ctx.constant(Constant::Str(name.clone()));
                ctx.emit(Op::MakeClass(class_name, method_count));
                let global = self.ensure_global(name);
                ctx.emit(Op::SetGlobal(global));
            }
            Stmt::Return { value, .. } => {
                let slot = if self.finally_scopes.is_empty() {
                    None
                } else {
                    Some(self.hidden_local(ctx, "return"))
                };
                if let Some(value) = value {
                    self.expr(value, ctx);
                } else {
                    ctx.emit(Op::Null);
                }
                if let Some(slot) = slot {
                    ctx.emit(Op::SetLocal(slot));
                    self.emit_unwind(0, 0, ctx, top);
                    ctx.emit(Op::GetLocal(slot));
                }
                ctx.emit(Op::Return);
            }
            Stmt::Expr { expr, .. } => {
                self.expr(expr, ctx);
                ctx.emit(Op::Pop);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => self.compile_if(branches, else_body.as_ref(), ctx, top),
            Stmt::Repeat { count, body, .. } => self.compile_repeat(count, body, ctx, top),
            Stmt::While {
                condition, body, ..
            } => self.compile_while(condition, body, ctx, top),
            Stmt::For {
                name,
                iterable,
                body,
                ..
            } => self.compile_for(name, iterable, body, ctx, top),
            Stmt::Break { .. } => {
                if let Some((handler_depth, finally_len)) = self
                    .loops
                    .last()
                    .map(|loop_ctx| (loop_ctx.handler_depth, loop_ctx.finally_len))
                {
                    self.emit_unwind(handler_depth, finally_len, ctx, top);
                    let jump = ctx.emit_placeholder(Op::Jump(0));
                    if let Some(loop_ctx) = self.loops.last_mut() {
                        loop_ctx.breaks.push(jump);
                    }
                }
            }
            Stmt::Continue { .. } => {
                if let Some((handler_depth, finally_len)) = self
                    .loops
                    .last()
                    .map(|loop_ctx| (loop_ctx.handler_depth, loop_ctx.finally_len))
                {
                    self.emit_unwind(handler_depth, finally_len, ctx, top);
                    let jump = ctx.emit_placeholder(Op::Jump(0));
                    if let Some(loop_ctx) = self.loops.last_mut() {
                        loop_ctx.continues.push(jump);
                    }
                }
            }
            Stmt::Try {
                body,
                catch_name,
                catch_body,
                has_catch,
                else_body,
                finally_body,
                ..
            } => self.compile_try(
                TryParts {
                    body,
                    catch_name,
                    catch_body,
                    has_catch: *has_catch,
                    else_body: else_body.as_ref(),
                    finally_body: finally_body.as_ref(),
                },
                ctx,
                top,
            ),
            Stmt::Throw { value, .. } => {
                self.expr(value, ctx);
                ctx.emit(Op::Throw);
            }
            Stmt::Match {
                subject,
                arms,
                else_body,
                ..
            } => self.compile_match(subject, arms, else_body.as_ref(), ctx, top),
        }
    }

    fn compile_match(
        &mut self,
        subject: &Expr,
        arms: &[(MatchPattern, Block)],
        else_body: Option<&Block>,
        ctx: &mut FnCtx,
        top: bool,
    ) {
        let value = self.hidden_local(ctx, "match");
        self.expr(subject, ctx);
        ctx.emit(Op::SetLocal(value));
        let mut end_jumps = Vec::new();
        for (pattern, body) in arms {
            ctx.emit(Op::GetLocal(value));
            match pattern {
                MatchPattern::Value(expr) => self.expr(expr, ctx),
                scalar => {
                    let constant = match scalar {
                        MatchPattern::Int(value) => Constant::Int(*value),
                        MatchPattern::Float(value) => Constant::Float(*value),
                        MatchPattern::Str(value) => Constant::Str(value.clone()),
                        MatchPattern::Bool(value) => Constant::Bool(*value),
                        MatchPattern::Null => Constant::Null,
                        MatchPattern::Value(_) => unreachable!(),
                    };
                    let index = ctx.constant(constant);
                    ctx.emit(Op::Const(index));
                }
            }
            ctx.emit(Op::Eq);
            let next = ctx.emit_placeholder(Op::JumpIfFalse(0));
            for statement in &body.statements {
                self.statement(statement, ctx, top);
            }
            end_jumps.push(ctx.emit_placeholder(Op::Jump(0)));
            let target = ctx.code.len() as u32;
            ctx.patch(next, target);
        }
        if let Some(body) = else_body {
            for statement in &body.statements {
                self.statement(statement, ctx, top);
            }
        }
        let end = ctx.code.len() as u32;
        for jump in end_jumps {
            ctx.patch(jump, end);
        }
    }

    fn compile_if(
        &mut self,
        branches: &[(Expr, Block)],
        else_body: Option<&Block>,
        ctx: &mut FnCtx,
        top: bool,
    ) {
        let mut end_jumps = Vec::new();
        for (condition, body) in branches {
            self.expr(condition, ctx);
            let next = ctx.emit_placeholder(Op::JumpIfFalse(0));
            for statement in &body.statements {
                self.statement(statement, ctx, top);
            }
            end_jumps.push(ctx.emit_placeholder(Op::Jump(0)));
            let target = ctx.code.len() as u32;
            ctx.patch(next, target);
        }
        if let Some(body) = else_body {
            for statement in &body.statements {
                self.statement(statement, ctx, top);
            }
        }
        let end = ctx.code.len() as u32;
        for jump in end_jumps {
            ctx.patch(jump, end);
        }
    }

    fn compile_while(&mut self, condition: &Expr, body: &Block, ctx: &mut FnCtx, top: bool) {
        let start = ctx.code.len() as u32;
        self.expr(condition, ctx);
        let exit = ctx.emit_placeholder(Op::JumpIfFalse(0));
        self.loops.push(LoopCtx {
            handler_depth: self.handler_depth,
            finally_len: self.finally_scopes.len(),
            ..LoopCtx::default()
        });
        for statement in &body.statements {
            self.statement(statement, ctx, top);
        }
        let back = ctx.emit_placeholder(Op::Jump(0));
        ctx.patch(back, start);
        let end = ctx.code.len() as u32;
        ctx.patch(exit, end);
        let loop_ctx = self.loops.pop().expect("loop context");
        for jump in loop_ctx.continues {
            ctx.patch(jump, start);
        }
        for jump in loop_ctx.breaks {
            ctx.patch(jump, end);
        }
    }

    fn compile_repeat(&mut self, count: &Expr, body: &Block, ctx: &mut FnCtx, top: bool) {
        let counter = self.hidden_local(ctx, "repeat");
        self.expr(count, ctx);
        ctx.emit(Op::CheckInt);
        ctx.emit(Op::SetLocal(counter));
        let start = ctx.code.len() as u32;
        ctx.emit(Op::GetLocal(counter));
        let zero = ctx.constant(Constant::Int(0));
        ctx.emit(Op::Const(zero));
        ctx.emit(Op::Gt);
        let exit = ctx.emit_placeholder(Op::JumpIfFalse(0));
        self.loops.push(LoopCtx {
            handler_depth: self.handler_depth,
            finally_len: self.finally_scopes.len(),
            ..LoopCtx::default()
        });
        for statement in &body.statements {
            self.statement(statement, ctx, top);
        }
        let decrement = ctx.code.len() as u32;
        ctx.emit(Op::GetLocal(counter));
        let one = ctx.constant(Constant::Int(1));
        ctx.emit(Op::Const(one));
        ctx.emit(Op::Sub);
        ctx.emit(Op::SetLocal(counter));
        let back = ctx.emit_placeholder(Op::Jump(0));
        ctx.patch(back, start);
        let end = ctx.code.len() as u32;
        ctx.patch(exit, end);
        let loop_ctx = self.loops.pop().expect("loop context");
        for jump in loop_ctx.continues {
            ctx.patch(jump, decrement);
        }
        for jump in loop_ctx.breaks {
            ctx.patch(jump, end);
        }
    }

    fn compile_for(
        &mut self,
        name: &str,
        iterable: &Expr,
        body: &Block,
        ctx: &mut FnCtx,
        top: bool,
    ) {
        let iterator = self.hidden_local(ctx, "iter");
        let index = self.hidden_local(ctx, "index");
        let values = self.hidden_local(ctx, "values");
        let length = self.hidden_local(ctx, "length");
        let local = if top {
            None
        } else {
            Some(ctx.ensure_local(name))
        };
        let global = if top {
            Some(self.ensure_global(name))
        } else {
            None
        };
        self.expr(iterable, ctx);
        ctx.emit(Op::SetLocal(iterator));
        ctx.emit(Op::GetLocal(iterator));
        ctx.emit(Op::Iterate);
        ctx.emit(Op::SetLocal(values));
        let len = ctx.constant(Constant::Str("len".into()));
        ctx.emit(Op::GetLocal(values));
        ctx.emit(Op::GetProp(len));
        ctx.emit(Op::SetLocal(length));
        let zero = ctx.constant(Constant::Int(0));
        ctx.emit(Op::Const(zero));
        ctx.emit(Op::SetLocal(index));
        let start = ctx.code.len() as u32;
        ctx.emit(Op::GetLocal(index));
        ctx.emit(Op::GetLocal(length));
        ctx.emit(Op::Lt);
        let exit = ctx.emit_placeholder(Op::JumpIfFalse(0));
        ctx.emit(Op::GetLocal(values));
        ctx.emit(Op::GetLocal(index));
        ctx.emit(Op::Index);
        if let Some(local) = local {
            ctx.emit(Op::SetLocal(local));
        } else if let Some(global) = global {
            ctx.emit(Op::SetGlobal(global));
        }
        self.loops.push(LoopCtx {
            handler_depth: self.handler_depth,
            finally_len: self.finally_scopes.len(),
            ..LoopCtx::default()
        });
        for statement in &body.statements {
            self.statement(statement, ctx, top);
        }
        let increment = ctx.code.len() as u32;
        ctx.emit(Op::GetLocal(index));
        let one = ctx.constant(Constant::Int(1));
        ctx.emit(Op::Const(one));
        ctx.emit(Op::Add);
        ctx.emit(Op::SetLocal(index));
        let back = ctx.emit_placeholder(Op::Jump(0));
        ctx.patch(back, start);
        let end = ctx.code.len() as u32;
        ctx.patch(exit, end);
        let loop_ctx = self.loops.pop().expect("loop context");
        for jump in loop_ctx.continues {
            ctx.patch(jump, increment);
        }
        for jump in loop_ctx.breaks {
            ctx.patch(jump, end);
        }
    }

    /// Pops the handlers opened inside the construct being left and runs every
    /// `finally` block crossed by the exit, innermost first.
    fn emit_unwind(
        &mut self,
        target_handler: usize,
        finally_from: usize,
        ctx: &mut FnCtx,
        top: bool,
    ) {
        let saved = self.handler_depth;
        while self.handler_depth > target_handler {
            ctx.emit(Op::TryEnd);
            self.handler_depth -= 1;
        }
        if finally_from >= self.finally_scopes.len() {
            self.handler_depth = saved;
            return;
        }
        // Each copy runs under its own handler, so an error raised by an inner
        // `finally` still runs the remaining outer ones before it is re-raised.
        let pending = self.hidden_local(ctx, "unwind_error");
        let rethrow = self.hidden_local(ctx, "unwind_rethrow");
        ctx.emit(Op::False);
        ctx.emit(Op::SetLocal(rethrow));
        for index in (finally_from..self.finally_scopes.len()).rev() {
            let block = self.finally_scopes[index].block.clone();
            let tail = self.finally_scopes.split_off(index);
            let begin = ctx.emit_placeholder(Op::TryBegin(0));
            self.handler_depth += 1;
            for statement in &block.statements {
                self.statement(statement, ctx, top);
            }
            self.handler_depth -= 1;
            ctx.emit(Op::TryEnd);
            let done = ctx.emit_placeholder(Op::Jump(0));
            let handler = ctx.code.len() as u32;
            ctx.patch(begin, handler);
            ctx.emit(Op::CatchValue);
            ctx.emit(Op::SetLocal(pending));
            ctx.emit(Op::True);
            ctx.emit(Op::SetLocal(rethrow));
            let after = ctx.code.len() as u32;
            ctx.patch(done, after);
            self.finally_scopes.extend(tail);
        }
        ctx.emit(Op::GetLocal(rethrow));
        let no_throw = ctx.emit_placeholder(Op::JumpIfFalse(0));
        ctx.emit(Op::GetLocal(pending));
        ctx.emit(Op::Throw);
        let end = ctx.code.len() as u32;
        ctx.patch(no_throw, end);
        self.handler_depth = saved;
    }

    fn compile_try(&mut self, parts: TryParts<'_>, ctx: &mut FnCtx, top: bool) {
        let TryParts {
            body,
            catch_name,
            catch_body,
            has_catch,
            else_body,
            finally_body,
        } = parts;
        let Some(finally_body) = finally_body else {
            let begin = ctx.emit_placeholder(Op::TryBegin(0));
            self.handler_depth += 1;
            for statement in &body.statements {
                self.statement(statement, ctx, top);
            }
            self.handler_depth -= 1;
            ctx.emit(Op::TryEnd);
            let skip = ctx.emit_placeholder(Op::Jump(0));
            let catch_target = ctx.code.len() as u32;
            ctx.patch(begin, catch_target);
            ctx.emit(Op::CatchValue);
            if let Some(name) = catch_name {
                let slot = ctx.declare_local(name);
                ctx.emit(Op::SetLocal(slot));
            } else {
                ctx.emit(Op::Pop);
            }
            for statement in &catch_body.statements {
                self.statement(statement, ctx, top);
            }
            let after_catch = else_body.map(|_| ctx.emit_placeholder(Op::Jump(0)));
            let else_start = ctx.code.len() as u32;
            ctx.patch(skip, else_start);
            if let Some(block) = else_body {
                for statement in &block.statements {
                    self.statement(statement, ctx, top);
                }
            }
            if let Some(after_catch) = after_catch {
                let end = ctx.code.len() as u32;
                ctx.patch(after_catch, end);
            }
            return;
        };

        // `finally` runs on normal completion, after `catch`, and while an
        // error from `catch` is unwinding; the error is re-thrown afterwards.
        let pending = self.hidden_local(ctx, "finally_error");
        let rethrow = self.hidden_local(ctx, "finally_rethrow");
        ctx.emit(Op::False);
        ctx.emit(Op::SetLocal(rethrow));

        self.finally_scopes.push(FinallyScope {
            block: finally_body.clone(),
        });
        let begin = ctx.emit_placeholder(Op::TryBegin(0));
        self.handler_depth += 1;
        for statement in &body.statements {
            self.statement(statement, ctx, top);
        }
        self.handler_depth -= 1;
        ctx.emit(Op::TryEnd);
        let skip = ctx.emit_placeholder(Op::Jump(0));

        let catch_target = ctx.code.len() as u32;
        ctx.patch(begin, catch_target);
        ctx.emit(Op::CatchValue);
        let after_catch = if has_catch {
            if let Some(name) = catch_name {
                let slot = ctx.declare_local(name);
                ctx.emit(Op::SetLocal(slot));
            } else {
                ctx.emit(Op::Pop);
            }
            let inner = ctx.emit_placeholder(Op::TryBegin(0));
            self.handler_depth += 1;
            for statement in &catch_body.statements {
                self.statement(statement, ctx, top);
            }
            self.handler_depth -= 1;
            ctx.emit(Op::TryEnd);
            let after_catch = ctx.emit_placeholder(Op::Jump(0));
            let inner_target = ctx.code.len() as u32;
            ctx.patch(inner, inner_target);
            ctx.emit(Op::CatchValue);
            ctx.emit(Op::SetLocal(pending));
            ctx.emit(Op::True);
            ctx.emit(Op::SetLocal(rethrow));
            Some(after_catch)
        } else {
            // `try { } finally { }`: hold the error and re-raise after cleanup.
            ctx.emit(Op::SetLocal(pending));
            ctx.emit(Op::True);
            ctx.emit(Op::SetLocal(rethrow));
            None
        };

        let else_start = ctx.code.len() as u32;
        ctx.patch(skip, else_start);
        if let Some(block) = else_body {
            // An error in `else` must still run `finally`, so guard it like the
            // catch body instead of letting it unwind past the cleanup.
            let inner = ctx.emit_placeholder(Op::TryBegin(0));
            self.handler_depth += 1;
            for statement in &block.statements {
                self.statement(statement, ctx, top);
            }
            self.handler_depth -= 1;
            ctx.emit(Op::TryEnd);
            let done = ctx.emit_placeholder(Op::Jump(0));
            let handler = ctx.code.len() as u32;
            ctx.patch(inner, handler);
            ctx.emit(Op::CatchValue);
            ctx.emit(Op::SetLocal(pending));
            ctx.emit(Op::True);
            ctx.emit(Op::SetLocal(rethrow));
            let after = ctx.code.len() as u32;
            ctx.patch(done, after);
        }
        let finally_start = ctx.code.len() as u32;
        if let Some(after_catch) = after_catch {
            ctx.patch(after_catch, finally_start);
        }
        self.finally_scopes.pop();
        for statement in &finally_body.statements {
            self.statement(statement, ctx, top);
        }
        ctx.emit(Op::GetLocal(rethrow));
        let no_throw = ctx.emit_placeholder(Op::JumpIfFalse(0));
        ctx.emit(Op::GetLocal(pending));
        ctx.emit(Op::Throw);
        let end = ctx.code.len() as u32;
        ctx.patch(no_throw, end);
    }

    fn hidden_local(&mut self, ctx: &mut FnCtx, prefix: &str) -> u16 {
        let name = format!("${prefix}{}", self.next_hidden);
        self.next_hidden += 1;
        ctx.declare_local(&name)
    }

    fn expr(&mut self, expr: &Expr, ctx: &mut FnCtx) {
        if let Some(span) = expr_span(expr) {
            self.set_span(ctx, span);
        }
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
            Expr::Lambda {
                params,
                defaults,
                body,
                span,
            } => {
                if self.nested_depth >= 64 {
                    self.diagnostics.push(Diagnostic::error(
                        "CTX204",
                        "functions are nested too deeply",
                        "الدوال المتداخلة أعمق من الحد المسموح",
                        *span,
                    ));
                } else {
                    let captures = closure_captures(params, body, &ctx.all_locals);
                    for capture in &captures {
                        match ctx.local(capture) {
                            Some(index) => ctx.emit(Op::GetCell(index)),
                            None => {
                                self.diagnostics.push(Diagnostic::error(
                                    "CTX204",
                                    format!("cannot capture '{capture}'"),
                                    "تعذر التقاط المتغير",
                                    *span,
                                ));
                                ctx.emit(Op::Null);
                            }
                        }
                    }
                    let proto = self.compile_nested_function(
                        "<lambda>",
                        Signature { params, defaults },
                        body,
                        false,
                        *span,
                        ClosureContext {
                            captures: &captures,
                            enclosing: &ctx.all_locals,
                        },
                    );
                    ctx.emit(Op::MakeClosure(proto, captures.len() as u16));
                }
            }
            Expr::Await { value, span } => {
                if !self.async_allowed {
                    self.diagnostics.push(Diagnostic::error(
                        "CTX204",
                        "await is only allowed inside async functions",
                        "await مسموح فقط داخل الدوال غير المتزامنة",
                        *span,
                    ));
                }
                self.expr(value, ctx);
                self.set_span(ctx, *span);
                ctx.emit(Op::Await);
            }
            Expr::Unary { op, operand, span } => {
                self.expr(operand, ctx);
                self.set_span(ctx, *span);
                ctx.emit(match op {
                    UnaryOp::Neg => Op::Neg,
                    UnaryOp::Not => Op::Not,
                    UnaryOp::BitNot => Op::BitNot,
                });
            }
            Expr::Binary {
                op: BinaryOp::And,
                left,
                right,
                span,
            } => {
                self.expr(left, ctx);
                ctx.emit(Op::Dup);
                let jump = ctx.emit_placeholder(Op::JumpIfFalse(0));
                ctx.emit(Op::Pop);
                self.expr(right, ctx);
                ctx.patch(jump, ctx.code.len() as u32);
                self.set_span(ctx, *span);
            }
            Expr::Binary {
                op: BinaryOp::Or,
                left,
                right,
                span,
            } => {
                self.expr(left, ctx);
                ctx.emit(Op::Dup);
                let jump = ctx.emit_placeholder(Op::JumpIfTrue(0));
                ctx.emit(Op::Pop);
                self.expr(right, ctx);
                ctx.patch(jump, ctx.code.len() as u32);
                self.set_span(ctx, *span);
            }
            Expr::Binary {
                op,
                left,
                right,
                span,
            } => {
                self.expr(left, ctx);
                self.expr(right, ctx);
                self.set_span(ctx, *span);
                ctx.emit(binary_op(*op));
            }
            Expr::Chain {
                operands,
                ops,
                span,
            } => {
                let mut previous = self.hidden_local(ctx, "cmp");
                self.expr(&operands[0], ctx);
                ctx.emit(Op::SetLocal(previous));
                let mut false_jumps = Vec::new();
                for (index, op) in ops.iter().enumerate() {
                    let next = self.hidden_local(ctx, "cmp");
                    self.expr(&operands[index + 1], ctx);
                    ctx.emit(Op::SetLocal(next));
                    ctx.emit(Op::GetLocal(previous));
                    ctx.emit(Op::GetLocal(next));
                    self.set_span(ctx, *span);
                    ctx.emit(binary_op(*op));
                    if index + 1 < ops.len() {
                        false_jumps.push(ctx.emit_placeholder(Op::JumpIfFalse(0)));
                    }
                    previous = next;
                }
                let end_jump = if false_jumps.is_empty() {
                    None
                } else {
                    Some(ctx.emit_placeholder(Op::Jump(0)))
                };
                let false_target = ctx.code.len() as u32;
                for jump in false_jumps {
                    ctx.patch(jump, false_target);
                }
                if let Some(jump) = end_jump {
                    ctx.emit(Op::False);
                    let end = ctx.code.len() as u32;
                    ctx.patch(jump, end);
                }
            }
            Expr::Call { callee, args, span } => {
                let (positional, kwargs, invalid) = partition_call_args(args);
                if invalid {
                    self.diagnostics.push(Diagnostic {
                        code: "CTX204",
                        severity: Severity::Error,
                        message_en: "positional argument follows a keyword argument".into(),
                        message_ar: "وسيط موضعي بعد وسيط مسمّى".into(),
                        span: *span,
                        line: None,
                        hint: None,
                    });
                }
                self.expr(callee, ctx);
                for arg in &positional {
                    self.expr(arg, ctx);
                }
                for (_, value) in &kwargs {
                    self.expr(value, ctx);
                }
                self.set_span(ctx, *span);
                if positional.len() > 255 || kwargs.len() > 255 {
                    self.diagnostics.push(Diagnostic {
                        code: "CTX204",
                        severity: Severity::Error,
                        message_en: "too many call arguments".into(),
                        message_ar: "عدد الوسائط كبير جدًا".into(),
                        span: *span,
                        line: None,
                        hint: None,
                    });
                }
                if kwargs.is_empty() {
                    ctx.emit(Op::Call(positional.len().min(255) as u8));
                } else {
                    let names = kwargs
                        .iter()
                        .map(|(name, _)| name.as_str())
                        .collect::<Vec<_>>()
                        .join(",");
                    let names = ctx.constant(Constant::Str(names));
                    ctx.emit(Op::CallKw(names, positional.len().min(255) as u8));
                }
            }
            Expr::MethodCall {
                object,
                name,
                args,
                span,
            } => {
                let (positional, kwargs, invalid) = partition_call_args(args);
                if invalid {
                    self.diagnostics.push(Diagnostic {
                        code: "CTX204",
                        severity: Severity::Error,
                        message_en: "positional argument follows a keyword argument".into(),
                        message_ar: "وسيط موضعي بعد وسيط مسمّى".into(),
                        span: *span,
                        line: None,
                        hint: None,
                    });
                }
                self.expr(object, ctx);
                self.set_span(ctx, *span);
                if kwargs.is_empty() {
                    for arg in &positional {
                        self.expr(arg, ctx);
                    }
                    let index = ctx.constant(Constant::Str(name.clone()));
                    ctx.emit(Op::CallMethod(index, positional.len().min(255) as u8));
                } else {
                    let method = ctx.constant(Constant::Str(name.clone()));
                    ctx.emit(Op::GetProp(method));
                    for arg in &positional {
                        self.expr(arg, ctx);
                    }
                    for (_, value) in &kwargs {
                        self.expr(value, ctx);
                    }
                    let names = kwargs
                        .iter()
                        .map(|(name, _)| name.as_str())
                        .collect::<Vec<_>>()
                        .join(",");
                    let names = ctx.constant(Constant::Str(names));
                    ctx.emit(Op::CallKw(names, positional.len().min(255) as u8));
                }
            }
            Expr::Member { object, name, span } => {
                self.expr(object, ctx);
                self.set_span(ctx, *span);
                let index = ctx.constant(Constant::Str(name.clone()));
                ctx.emit(Op::GetProp(index));
            }
            Expr::Index {
                object,
                index,
                span,
            } => {
                self.expr(object, ctx);
                self.expr(index, ctx);
                self.set_span(ctx, *span);
                ctx.emit(Op::Index);
            }
            Expr::Kwarg { value, .. } => self.expr(value, ctx),
        }
    }
}

fn partition_call_args(args: &[Expr]) -> (Vec<&Expr>, Vec<(String, &Expr)>, bool) {
    let mut positional = Vec::new();
    let mut kwargs = Vec::new();
    let mut saw_keyword = false;
    let mut invalid = false;
    for arg in args {
        match arg {
            Expr::Kwarg { name, value, .. } => {
                saw_keyword = true;
                kwargs.push((name.clone(), value.as_ref()));
            }
            _ => {
                invalid |= saw_keyword;
                positional.push(arg);
            }
        }
    }
    (positional, kwargs, invalid)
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
        BinaryOp::MatMul => Op::MatMul,
        BinaryOp::Eq => Op::Eq,
        BinaryOp::Ne => Op::Ne,
        BinaryOp::Lt => Op::Lt,
        BinaryOp::Le => Op::Le,
        BinaryOp::Gt => Op::Gt,
        BinaryOp::Ge => Op::Ge,
        BinaryOp::In => Op::In,
        BinaryOp::NotIn => Op::NotIn,
        BinaryOp::BitAnd => Op::BitAnd,
        BinaryOp::BitOr => Op::BitOr,
        BinaryOp::BitXor => Op::BitXor,
        BinaryOp::Shl => Op::Shl,
        BinaryOp::Shr => Op::Shr,
        BinaryOp::And | BinaryOp::Or => unreachable!("short-circuit handled above"),
    }
}

fn expr_span(expr: &Expr) -> Option<Span> {
    match expr {
        Expr::Unary { span, .. }
        | Expr::Lambda { span, .. }
        | Expr::Await { span, .. }
        | Expr::Binary { span, .. }
        | Expr::Chain { span, .. }
        | Expr::Call { span, .. }
        | Expr::MethodCall { span, .. }
        | Expr::Member { span, .. }
        | Expr::Index { span, .. }
        | Expr::Kwarg { span, .. } => Some(*span),
        _ => None,
    }
}

fn declares_class(statement: &Stmt, name: &str) -> bool {
    match statement {
        Stmt::Class { name: declared, .. } => declared == name,
        Stmt::Decorated { target, .. } => declares_class(target, name),
        _ => false,
    }
}

fn decorated_name(statement: &Stmt) -> Option<&str> {
    match statement {
        Stmt::Func { name, .. } | Stmt::Class { name, .. } => Some(name),
        Stmt::Decorated { target, .. } => decorated_name(target),
        _ => None,
    }
}

fn statement_span(statement: &Stmt) -> Span {
    match statement {
        Stmt::Assign { span, .. }
        | Stmt::Unpack { span, .. }
        | Stmt::Decorated { span, .. }
        | Stmt::Show { span, .. }
        | Stmt::If { span, .. }
        | Stmt::Repeat { span, .. }
        | Stmt::While { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Func { span, .. }
        | Stmt::Class { span, .. }
        | Stmt::Return { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::Input { span, .. }
        | Stmt::Try { span, .. }
        | Stmt::Throw { span, .. }
        | Stmt::Match { span, .. }
        | Stmt::Pass { span }
        | Stmt::Expr { span, .. } => *span,
    }
}

struct TryParts<'a> {
    body: &'a Block,
    catch_name: &'a Option<String>,
    catch_body: &'a Block,
    has_catch: bool,
    else_body: Option<&'a Block>,
    finally_body: Option<&'a Block>,
}

#[derive(Default)]
struct LoopCtx {
    breaks: Vec<usize>,
    continues: Vec<usize>,
    handler_depth: usize,
    finally_len: usize,
}

struct FinallyScope {
    block: Block,
}

struct FnCtx {
    name: String,
    arity: u8,
    param_names: Vec<String>,
    variadic: bool,
    defaults: Vec<Option<Constant>>,
    locals: HashMap<String, u16>,
    constants: Vec<Constant>,
    code: Vec<Op>,
    lines: Vec<u32>,
    line: u32,
    column: u32,
    all_locals: HashSet<String>,
    params: HashSet<String>,
}

impl FnCtx {
    fn new(name: &str, arity: u8) -> Self {
        Self {
            name: name.to_string(),
            arity,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: HashMap::new(),
            constants: Vec::new(),
            code: Vec::new(),
            lines: Vec::new(),
            line: 1,
            column: 1,
            all_locals: HashSet::new(),
            params: HashSet::new(),
        }
    }

    fn set_location(&mut self, line: u32, column: u32) {
        self.line = line;
        self.column = column;
    }

    fn emit(&mut self, op: Op) {
        self.code.push(op);
        self.lines
            .push(crate::module::pack_location(self.line, self.column));
    }

    fn emit_placeholder(&mut self, op: Op) -> usize {
        let index = self.code.len();
        self.emit(op);
        index
    }

    fn patch(&mut self, index: usize, target: u32) {
        self.code[index] = match self.code[index] {
            Op::Jump(_) => Op::Jump(target),
            Op::TryBegin(_) => Op::TryBegin(target),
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
            param_names: self.param_names,
            variadic: self.variadic,
            defaults: self.defaults,
            locals: self.locals.len() as u16,
            constants: self.constants,
            code: self.code,
            lines: self.lines,
        }
    }
}

fn constant_expr(expr: &Expr) -> Option<Constant> {
    match expr {
        Expr::Int(value) => Some(Constant::Int(*value)),
        Expr::Float(value) => Some(Constant::Float(*value)),
        Expr::Str(value) => Some(Constant::Str(value.clone())),
        Expr::Bool(value) => Some(Constant::Bool(*value)),
        Expr::Null => Some(Constant::Null),
        Expr::Unary {
            op: UnaryOp::Neg,
            operand,
            ..
        } => match constant_expr(operand)? {
            Constant::Int(value) => value.checked_neg().map(Constant::Int),
            Constant::Float(value) => Some(Constant::Float(-value)),
            _ => None,
        },
        _ => None,
    }
}

fn normalize_params(params: &[String]) -> (Vec<String>, bool) {
    let variadic = params.last().is_some_and(|param| param.starts_with('*'));
    let names = params
        .iter()
        .map(|param| param.strip_prefix('*').unwrap_or(param).to_string())
        .collect();
    (names, variadic)
}

fn collect_all_locals(params: &[String], body: &Block) -> HashSet<String> {
    let mut names: HashSet<String> = params.iter().cloned().collect();
    collect_locals_block(&body.statements, &mut names);
    names
}

fn collect_locals_block(statements: &[Stmt], names: &mut HashSet<String>) {
    for statement in statements {
        match statement {
            Stmt::Assign {
                target: Expr::Ident(name),
                ..
            } => {
                names.insert(name.clone());
            }
            Stmt::Input { name, .. } => {
                names.insert(name.clone());
            }
            Stmt::For { name, body, .. } => {
                names.insert(name.clone());
                collect_locals_block(&body.statements, names);
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } => {
                collect_locals_block(&body.statements, names);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (_, block) in branches {
                    collect_locals_block(&block.statements, names);
                }
                if let Some(block) = else_body {
                    collect_locals_block(&block.statements, names);
                }
            }
            Stmt::Try {
                body,
                catch_name,
                catch_body,
                else_body,
                finally_body,
                ..
            } => {
                if let Some(name) = catch_name {
                    names.insert(name.clone());
                }
                collect_locals_block(&body.statements, names);
                collect_locals_block(&catch_body.statements, names);
                if let Some(block) = else_body {
                    collect_locals_block(&block.statements, names);
                }
                if let Some(block) = finally_body {
                    collect_locals_block(&block.statements, names);
                }
            }
            Stmt::Match {
                arms, else_body, ..
            } => {
                for (_, block) in arms {
                    collect_locals_block(&block.statements, names);
                }
                if let Some(block) = else_body {
                    collect_locals_block(&block.statements, names);
                }
            }
            Stmt::Func { name, .. } => {
                names.insert(name.clone());
            }
            _ => {}
        }
    }
}

fn collect_used_names(body: &Block) -> HashSet<String> {
    let mut names = HashSet::new();
    collect_used_block(&body.statements, &mut names);
    names
}

fn collect_used_block(statements: &[Stmt], names: &mut HashSet<String>) {
    for statement in statements {
        match statement {
            Stmt::Show { value, .. } => collect_used_expr(value, names),
            Stmt::Assign { target, value, .. } => {
                if !matches!(target, Expr::Ident(_)) {
                    collect_used_expr(target, names);
                }
                collect_used_expr(value, names);
            }
            Stmt::Unpack { targets, value, .. } => {
                for target in targets {
                    collect_used_expr(target, names);
                }
                collect_used_expr(value, names);
            }
            Stmt::Decorated {
                decorator, target, ..
            } => {
                collect_used_expr(decorator, names);
                collect_used_block(std::slice::from_ref(target.as_ref()), names);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (condition, block) in branches {
                    collect_used_expr(condition, names);
                    collect_used_block(&block.statements, names);
                }
                if let Some(block) = else_body {
                    collect_used_block(&block.statements, names);
                }
            }
            Stmt::Repeat { count, body, .. } => {
                collect_used_expr(count, names);
                collect_used_block(&body.statements, names);
            }
            Stmt::While {
                condition, body, ..
            } => {
                collect_used_expr(condition, names);
                collect_used_block(&body.statements, names);
            }
            Stmt::For { iterable, body, .. } => {
                collect_used_expr(iterable, names);
                collect_used_block(&body.statements, names);
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    collect_used_expr(value, names);
                }
            }
            Stmt::Try {
                body,
                catch_body,
                else_body,
                finally_body,
                ..
            } => {
                collect_used_block(&body.statements, names);
                collect_used_block(&catch_body.statements, names);
                if let Some(block) = else_body {
                    collect_used_block(&block.statements, names);
                }
                if let Some(block) = finally_body {
                    collect_used_block(&block.statements, names);
                }
            }
            Stmt::Throw { value, .. } => collect_used_expr(value, names),
            Stmt::Match {
                subject,
                arms,
                else_body,
                ..
            } => {
                collect_used_expr(subject, names);
                for (_, block) in arms {
                    collect_used_block(&block.statements, names);
                }
                if let Some(block) = else_body {
                    collect_used_block(&block.statements, names);
                }
            }
            Stmt::Expr { expr, .. } => collect_used_expr(expr, names),
            Stmt::Func { .. }
            | Stmt::Class { .. }
            | Stmt::Input { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Pass { .. } => {}
        }
    }
}

fn collect_used_expr(expr: &Expr, names: &mut HashSet<String>) {
    match expr {
        Expr::Ident(name) => {
            names.insert(name.clone());
        }
        Expr::List(items) => {
            for item in items {
                collect_used_expr(item, names);
            }
        }
        Expr::Dict(pairs) => {
            for (key, value) in pairs {
                collect_used_expr(key, names);
                collect_used_expr(value, names);
            }
        }
        Expr::Unary { operand, .. } => collect_used_expr(operand, names),
        Expr::Lambda { params, body, .. } => {
            let mut used = collect_used_names(body);
            for param in params {
                used.remove(param);
            }
            names.extend(used);
        }
        Expr::Await { value, .. } => collect_used_expr(value, names),
        Expr::Binary { left, right, .. } => {
            collect_used_expr(left, names);
            collect_used_expr(right, names);
        }
        Expr::Chain { operands, .. } => {
            for operand in operands {
                collect_used_expr(operand, names);
            }
        }
        Expr::Call { callee, args, .. } => {
            collect_used_expr(callee, names);
            for arg in args {
                collect_used_expr(arg, names);
            }
        }
        Expr::Member { object, .. } => collect_used_expr(object, names),
        Expr::MethodCall { object, args, .. } => {
            collect_used_expr(object, names);
            for arg in args {
                collect_used_expr(arg, names);
            }
        }
        Expr::Index { object, index, .. } => {
            collect_used_expr(object, names);
            collect_used_expr(index, names);
        }
        Expr::Kwarg { value, .. } => collect_used_expr(value, names),
        Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null => {}
    }
}

fn closure_captures(params: &[String], body: &Block, enclosing: &HashSet<String>) -> Vec<String> {
    let params: HashSet<&str> = params
        .iter()
        .map(|param| param.strip_prefix('*').unwrap_or(param))
        .collect();
    let mut candidates = collect_used_names(body);
    candidates.extend(collect_all_locals(&[], body));
    candidates.extend(nested_func_captures(body, enclosing));
    let mut captures: Vec<String> = candidates
        .into_iter()
        .filter(|name| !params.contains(name.as_str()) && enclosing.contains(name))
        .collect();
    captures.sort();
    captures
}

fn nested_func_captures(body: &Block, enclosing: &HashSet<String>) -> HashSet<String> {
    let mut out = HashSet::new();
    collect_nested_captures_block(&body.statements, enclosing, &mut out);
    out
}

fn collect_nested_captures_block(
    statements: &[Stmt],
    enclosing: &HashSet<String>,
    out: &mut HashSet<String>,
) {
    for statement in statements {
        match statement {
            Stmt::Func { params, body, .. } => {
                out.extend(closure_captures(params, body, enclosing));
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } | Stmt::For { body, .. } => {
                collect_nested_captures_block(&body.statements, enclosing, out);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (_, block) in branches {
                    collect_nested_captures_block(&block.statements, enclosing, out);
                }
                if let Some(block) = else_body {
                    collect_nested_captures_block(&block.statements, enclosing, out);
                }
            }
            Stmt::Try {
                body,
                catch_body,
                else_body,
                finally_body,
                ..
            } => {
                collect_nested_captures_block(&body.statements, enclosing, out);
                collect_nested_captures_block(&catch_body.statements, enclosing, out);
                if let Some(block) = else_body {
                    collect_nested_captures_block(&block.statements, enclosing, out);
                }
                if let Some(block) = finally_body {
                    collect_nested_captures_block(&block.statements, enclosing, out);
                }
            }
            Stmt::Match {
                arms, else_body, ..
            } => {
                for (_, block) in arms {
                    collect_nested_captures_block(&block.statements, enclosing, out);
                }
                if let Some(block) = else_body {
                    collect_nested_captures_block(&block.statements, enclosing, out);
                }
            }
            _ => {}
        }
    }
}

fn captured_locals(body: &Block, all_locals: &HashSet<String>) -> HashSet<String> {
    let mut captured = HashSet::new();
    collect_captured_block(&body.statements, all_locals, &mut captured);
    captured
}

fn collect_captured_block(
    statements: &[Stmt],
    all_locals: &HashSet<String>,
    captured: &mut HashSet<String>,
) {
    for statement in statements {
        match statement {
            Stmt::Assign { target, value, .. } => {
                collect_captured_expr(target, all_locals, captured);
                collect_captured_expr(value, all_locals, captured);
            }
            Stmt::Unpack { targets, value, .. } => {
                for target in targets {
                    collect_captured_expr(target, all_locals, captured);
                }
                collect_captured_expr(value, all_locals, captured);
            }
            Stmt::Decorated {
                decorator, target, ..
            } => {
                collect_captured_expr(decorator, all_locals, captured);
                collect_captured_block(std::slice::from_ref(target.as_ref()), all_locals, captured);
            }
            Stmt::Show { value, .. } | Stmt::Throw { value, .. } => {
                collect_captured_expr(value, all_locals, captured);
            }
            Stmt::Return {
                value: Some(value), ..
            }
            | Stmt::Expr { expr: value, .. } => {
                collect_captured_expr(value, all_locals, captured);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (condition, block) in branches {
                    collect_captured_expr(condition, all_locals, captured);
                    collect_captured_block(&block.statements, all_locals, captured);
                }
                if let Some(block) = else_body {
                    collect_captured_block(&block.statements, all_locals, captured);
                }
            }
            Stmt::Repeat { count, body, .. } => {
                collect_captured_expr(count, all_locals, captured);
                collect_captured_block(&body.statements, all_locals, captured);
            }
            Stmt::While {
                condition, body, ..
            } => {
                collect_captured_expr(condition, all_locals, captured);
                collect_captured_block(&body.statements, all_locals, captured);
            }
            Stmt::For { iterable, body, .. } => {
                collect_captured_expr(iterable, all_locals, captured);
                collect_captured_block(&body.statements, all_locals, captured);
            }
            Stmt::Func { params, body, .. } => {
                for name in closure_captures(params, body, all_locals) {
                    captured.insert(name);
                }
            }
            Stmt::Class { body, .. } => {
                collect_captured_block(&body.statements, all_locals, captured);
            }
            Stmt::Try {
                body,
                catch_body,
                else_body,
                finally_body,
                ..
            } => {
                collect_captured_block(&body.statements, all_locals, captured);
                collect_captured_block(&catch_body.statements, all_locals, captured);
                if let Some(block) = else_body {
                    collect_captured_block(&block.statements, all_locals, captured);
                }
                if let Some(block) = finally_body {
                    collect_captured_block(&block.statements, all_locals, captured);
                }
            }
            Stmt::Match {
                subject,
                arms,
                else_body,
                ..
            } => {
                collect_captured_expr(subject, all_locals, captured);
                for (_, block) in arms {
                    collect_captured_block(&block.statements, all_locals, captured);
                }
                if let Some(block) = else_body {
                    collect_captured_block(&block.statements, all_locals, captured);
                }
            }
            Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Input { .. }
            | Stmt::Pass { .. }
            | Stmt::Return { value: None, .. } => {}
        }
    }
}

fn collect_captured_expr(
    expr: &Expr,
    all_locals: &HashSet<String>,
    captured: &mut HashSet<String>,
) {
    match expr {
        Expr::Lambda { params, body, .. } => {
            for name in closure_captures(params, body, all_locals) {
                captured.insert(name);
            }
        }
        Expr::List(items) => {
            for item in items {
                collect_captured_expr(item, all_locals, captured);
            }
        }
        Expr::Dict(pairs) => {
            for (key, value) in pairs {
                collect_captured_expr(key, all_locals, captured);
                collect_captured_expr(value, all_locals, captured);
            }
        }
        Expr::Unary { operand, .. } | Expr::Await { value: operand, .. } => {
            collect_captured_expr(operand, all_locals, captured);
        }
        Expr::Binary { left, right, .. } => {
            collect_captured_expr(left, all_locals, captured);
            collect_captured_expr(right, all_locals, captured);
        }
        Expr::Chain { operands, .. } => {
            for operand in operands {
                collect_captured_expr(operand, all_locals, captured);
            }
        }
        Expr::Call { callee, args, .. } => {
            collect_captured_expr(callee, all_locals, captured);
            for arg in args {
                collect_captured_expr(arg, all_locals, captured);
            }
        }
        Expr::Member { object, .. } => collect_captured_expr(object, all_locals, captured),
        Expr::MethodCall { object, args, .. } => {
            collect_captured_expr(object, all_locals, captured);
            for arg in args {
                collect_captured_expr(arg, all_locals, captured);
            }
        }
        Expr::Index { object, index, .. } => {
            collect_captured_expr(object, all_locals, captured);
            collect_captured_expr(index, all_locals, captured);
        }
        Expr::Kwarg { value, .. } => collect_captured_expr(value, all_locals, captured),
        Expr::Ident(_)
        | Expr::Int(_)
        | Expr::Float(_)
        | Expr::Str(_)
        | Expr::Bool(_)
        | Expr::Null => {}
    }
}
