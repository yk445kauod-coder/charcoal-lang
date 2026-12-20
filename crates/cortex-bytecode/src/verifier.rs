use std::collections::VecDeque;

use cortex_syntax::{Diagnostic, Severity, Span};

use crate::module::{FunctionProto, Module};
use crate::op::Op;

pub fn verify(module: &Module) -> Result<(), Vec<Diagnostic>> {
    if module.main >= module.functions.len() {
        return Err(vec![bad(
            module,
            "main index is outside the function table",
        )]);
    }
    if module.functions[module.main].arity != 0 {
        return Err(vec![bad(module, "main function must take no arguments")]);
    }
    for function in &module.functions {
        verify_function(module, function)?;
    }
    Ok(())
}

fn verify_function(module: &Module, function: &FunctionProto) -> Result<(), Vec<Diagnostic>> {
    if function.lines.len() != function.code.len() {
        return Err(vec![bad(
            module,
            &format!("function '{}' line table length mismatch", function.name),
        )]);
    }
    if function.arity as u16 > function.locals {
        return Err(vec![bad(
            module,
            &format!(
                "function '{}' arity {} exceeds local count {}",
                function.name, function.arity, function.locals
            ),
        )]);
    }
    if !matches!(function.code.last(), Some(Op::Return)) {
        return Err(vec![bad(
            module,
            &format!("function '{}' does not end with Return", function.name),
        )]);
    }

    for (index, op) in function.code.iter().enumerate() {
        check_operands(module, function, index, *op)?;
    }

    let mut states: Vec<Option<State>> = vec![None; function.code.len()];
    let mut queue = VecDeque::new();
    states[0] = Some(State {
        stack: 0,
        handlers: Vec::new(),
    });
    queue.push_back(0);
    while let Some(pc) = queue.pop_front() {
        let state = states[pc].clone().expect("queued state");
        let (_, successors) = step(module, function, pc, state)?;
        for (target, next) in successors {
            if target >= function.code.len() {
                return Err(vec![bad(
                    module,
                    &format!(
                        "function '{}' instruction {pc}: execution falls off the end",
                        function.name
                    ),
                )]);
            }
            match &states[target] {
                None => {
                    states[target] = Some(next);
                    queue.push_back(target);
                }
                Some(existing) if existing != &next => {
                    return Err(vec![bad(
                        module,
                        &format!(
                            "function '{}' instruction {target}: inconsistent stack or handler state on incoming edge",
                            function.name
                        ),
                    )]);
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    stack: usize,
    handlers: Vec<Handler>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Handler {
    target: u32,
    stack: usize,
}

fn check_operands(
    module: &Module,
    function: &FunctionProto,
    index: usize,
    op: Op,
) -> Result<(), Vec<Diagnostic>> {
    let fail = |message: &str| {
        Err(vec![bad(
            module,
            &format!(
                "function '{}' instruction {index}: {message}",
                function.name
            ),
        )])
    };
    match op {
        Op::Const(constant) if constant as usize >= function.constants.len() => {
            fail("constant index out of range")
        }
        Op::GetLocal(local) | Op::SetLocal(local) | Op::GetCell(local)
            if local >= function.locals =>
        {
            fail("local index out of range")
        }
        Op::GetGlobal(global) | Op::SetGlobal(global)
            if global as usize >= module.globals.len() =>
        {
            fail("global index out of range")
        }
        Op::Jump(target)
        | Op::JumpIfFalse(target)
        | Op::JumpIfTrue(target)
        | Op::TryBegin(target)
            if target as usize >= function.code.len() =>
        {
            fail("jump target out of range")
        }
        Op::TryBegin(target)
            if !matches!(function.code.get(target as usize), Some(Op::CatchValue)) =>
        {
            fail("try target must be a CatchValue")
        }
        Op::MakeFunction(proto) | Op::MakeAsyncFunction(proto)
            if proto as usize >= module.functions.len() =>
        {
            fail("function index out of range")
        }
        Op::MakeCell(local) if local >= function.locals => fail("local index out of range"),
        Op::MakeClosure(proto, count) | Op::MakeAsyncClosure(proto, count) => {
            let Some(target) = module.functions.get(proto as usize) else {
                return fail("function index out of range");
            };
            if count > target.locals {
                return fail("closure captures exceed locals");
            }
            Ok(())
        }
        Op::MakeClass(name, _) | Op::GetProp(name) | Op::SetProp(name) | Op::CallKw(name, _) => {
            if name as usize >= function.constants.len() {
                return fail("name constant out of range");
            }
            if !matches!(
                function.constants.get(name as usize),
                Some(crate::Constant::Str(_))
            ) {
                return fail("name constant must be a string");
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

type Successors = Vec<(usize, State)>;

fn step(
    module: &Module,
    function: &FunctionProto,
    pc: usize,
    mut state: State,
) -> Result<(State, Successors), Vec<Diagnostic>> {
    let fail = |message: &str| {
        Err(vec![bad(
            module,
            &format!("function '{}' instruction {pc}: {message}", function.name),
        )])
    };
    let mut successors = Vec::new();
    let fallthrough = pc + 1;
    if !matches!(function.code[pc], Op::Return)
        && let Some(handler) = state.handlers.last()
        && state.stack < handler.stack
    {
        return fail("stack drops below the active handler depth");
    }
    match function.code[pc] {
        Op::Const(_)
        | Op::Null
        | Op::True
        | Op::False
        | Op::Input
        | Op::GetLocal(_)
        | Op::GetCell(_)
        | Op::GetGlobal(_)
        | Op::MakeFunction(_)
        | Op::MakeAsyncFunction(_)
        | Op::CatchValue => {
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::MakeCell(_) => {
            successors.push((fallthrough, state.clone()));
        }
        Op::MakeClosure(_, count) | Op::MakeAsyncClosure(_, count) => {
            if state.stack < count as usize {
                return fail("stack underflow");
            }
            state.stack -= count as usize;
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::SetLocal(_) | Op::SetGlobal(_) | Op::Pop | Op::Throw => {
            if state.stack == 0 {
                return fail("stack underflow");
            }
            state.stack -= 1;
            if !matches!(function.code[pc], Op::Throw) {
                successors.push((fallthrough, state.clone()));
            }
        }
        Op::Dup => {
            if state.stack == 0 {
                return fail("stack underflow");
            }
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::Add
        | Op::Sub
        | Op::Mul
        | Op::Div
        | Op::FloorDiv
        | Op::Mod
        | Op::Pow
        | Op::MatMul
        | Op::Eq
        | Op::Ne
        | Op::Lt
        | Op::Le
        | Op::Gt
        | Op::Ge
        | Op::In
        | Op::NotIn
        | Op::BitAnd
        | Op::BitOr
        | Op::BitXor
        | Op::Shl
        | Op::Shr => {
            if state.stack < 2 {
                return fail("stack underflow");
            }
            state.stack -= 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::CallMethod(_, argc) => {
            let needed = argc as usize + 1;
            if state.stack < needed {
                return fail("stack underflow");
            }
            state.stack -= argc as usize;
            successors.push((fallthrough, state.clone()));
        }
        Op::Neg | Op::Not | Op::BitNot | Op::Await | Op::Iterate | Op::CheckInt => {
            if state.stack == 0 {
                return fail("stack underflow");
            }
            successors.push((fallthrough, state.clone()));
        }
        Op::Jump(target) => {
            successors.push((target as usize, state.clone()));
        }
        Op::JumpIfFalse(target) | Op::JumpIfTrue(target) => {
            if state.stack == 0 {
                return fail("stack underflow");
            }
            state.stack -= 1;
            successors.push((target as usize, state.clone()));
            successors.push((fallthrough, state.clone()));
        }
        Op::TryBegin(target) => {
            successors.push((fallthrough, {
                let mut normal = state.clone();
                normal.handlers.push(Handler {
                    target,
                    stack: state.stack,
                });
                normal
            }));
            successors.push((target as usize, state.clone()));
        }
        Op::TryEnd => {
            if state.handlers.pop().is_none() {
                return fail("TryEnd without an active handler");
            }
            successors.push((fallthrough, state.clone()));
        }
        Op::Return => {
            if state.stack != 1 {
                return fail("Return requires exactly one value");
            }
            state.stack = 0;
        }
        Op::MakeClass(_, count) => {
            let needed = 1 + count as usize * 2;
            if state.stack < needed {
                return fail("stack underflow");
            }
            state.stack -= needed;
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::Call(argc) => {
            let needed = argc as usize + 1;
            if state.stack < needed {
                return fail("stack underflow");
            }
            state.stack -= needed;
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::CallKw(names, argc) => {
            let keyword_count = match function.constants.get(names as usize) {
                Some(crate::Constant::Str(names)) => names.split(',').count(),
                _ => 0,
            };
            let needed = argc as usize + keyword_count + 1;
            if state.stack < needed {
                return fail("stack underflow");
            }
            state.stack -= needed;
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::MakeList(count) => {
            if state.stack < count as usize {
                return fail("stack underflow");
            }
            state.stack -= count as usize;
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::MakeDict(count) => {
            let needed = count as usize * 2;
            if state.stack < needed {
                return fail("stack underflow");
            }
            state.stack -= needed;
            state.stack += 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::Index => {
            if state.stack < 2 {
                return fail("stack underflow");
            }
            state.stack -= 1;
            successors.push((fallthrough, state.clone()));
        }
        Op::SetIndex => {
            if state.stack < 3 {
                return fail("stack underflow");
            }
            state.stack -= 3;
            successors.push((fallthrough, state.clone()));
        }
        Op::UnpackCheck(_) => {
            if state.stack == 0 {
                return fail("stack underflow");
            }
            successors.push((fallthrough, state.clone()));
        }
        Op::GetProp(_) => {
            if state.stack == 0 {
                return fail("stack underflow");
            }
            successors.push((fallthrough, state.clone()));
        }
        Op::SetProp(_) => {
            if state.stack < 2 {
                return fail("stack underflow");
            }
            state.stack -= 2;
            successors.push((fallthrough, state.clone()));
        }
        Op::Show => {
            if state.stack == 0 {
                return fail("stack underflow");
            }
            state.stack -= 1;
            successors.push((fallthrough, state.clone()));
        }
    }
    Ok((state, successors))
}

fn bad(module: &Module, message: &str) -> Diagnostic {
    Diagnostic {
        code: "CTX204",
        severity: Severity::Error,
        message_en: format!("invalid bytecode in module '{}': {message}", module.name),
        message_ar: "بايت كود غير صالح".into(),
        span: Span {
            source: 0,
            start: 0,
            end: 0,
        },
        line: None,
        hint: Some(message.into()),
    }
}
