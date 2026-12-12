use charcoal_syntax::{Diagnostic, Severity, Span};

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
    let mut stack = 0usize;
    for (index, op) in function.code.iter().enumerate() {
        let fail = |message: &str| {
            Err(vec![bad(
                module,
                &format!(
                    "function '{}' instruction {index}: {message}",
                    function.name
                ),
            )])
        };
        match *op {
            Op::Const(constant) => {
                if constant as usize >= function.constants.len() {
                    return fail("constant index out of range");
                }
                stack += 1;
            }
            Op::Null | Op::True | Op::False | Op::Input => stack += 1,
            Op::GetLocal(local) => {
                if local >= function.locals {
                    return fail("local index out of range");
                }
                stack += 1;
            }
            Op::SetLocal(local) => {
                if local >= function.locals {
                    return fail("local index out of range");
                }
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
            Op::GetGlobal(index) => {
                if index as usize >= module.globals.len() {
                    return fail("global index out of range");
                }
                stack += 1;
            }
            Op::SetGlobal(index) => {
                if index as usize >= module.globals.len() {
                    return fail("global index out of range");
                }
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
            Op::Pop => {
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
            Op::Dup => {
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack += 1;
            }
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::FloorDiv
            | Op::Mod
            | Op::Pow
            | Op::Eq
            | Op::Ne
            | Op::Lt
            | Op::Le
            | Op::Gt
            | Op::Ge => {
                if stack < 2 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
            Op::Neg | Op::Not => {
                if stack == 0 {
                    return fail("stack underflow");
                }
            }
            Op::Jump(target) | Op::TryBegin(target) => {
                if target as usize >= function.code.len() {
                    return fail("jump target out of range");
                }
            }
            Op::TryEnd => {}
            Op::Throw => {
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
            Op::CatchValue => stack += 1,
            Op::JumpIfFalse(target) | Op::JumpIfTrue(target) => {
                if target as usize >= function.code.len() {
                    return fail("jump target out of range");
                }
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
            Op::MakeFunction(index) | Op::MakeAsyncFunction(index) => {
                if index as usize >= module.functions.len() {
                    return fail("function index out of range");
                }
                stack += 1;
            }
            Op::Await => {
                if stack == 0 {
                    return fail("stack underflow");
                }
            }
            Op::MakeClass(name, count) => {
                if name as usize >= function.constants.len() {
                    return fail("class name constant out of range");
                }
                if !matches!(
                    function.constants.get(name as usize),
                    Some(crate::Constant::Str(_))
                ) {
                    return fail("class name constant must be a string");
                }
                let needed = 1 + count as usize * 2;
                if stack < needed {
                    return fail("stack underflow");
                }
                stack -= needed;
                stack += 1;
            }
            Op::Call(argc) => {
                let needed = argc as usize + 1;
                if stack < needed {
                    return fail("stack underflow");
                }
                stack -= needed;
                stack += 1;
            }
            Op::Return => {
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack -= 1;
                if stack != 0 {
                    return fail("stack not empty at return");
                }
            }
            Op::MakeList(count) => {
                if stack < count as usize {
                    return fail("stack underflow");
                }
                stack -= count as usize;
                stack += 1;
            }
            Op::MakeDict(count) => {
                let needed = count as usize * 2;
                if stack < needed {
                    return fail("stack underflow");
                }
                stack -= needed;
                stack += 1;
            }
            Op::Index => {
                if stack < 2 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
            Op::SetIndex => {
                if stack < 3 {
                    return fail("stack underflow");
                }
                stack -= 3;
            }
            Op::GetProp(name) | Op::SetProp(name) => {
                if name as usize >= function.constants.len() {
                    return fail("property name constant out of range");
                }
                if !matches!(
                    function.constants.get(name as usize),
                    Some(crate::Constant::Str(_))
                ) {
                    return fail("property name constant must be a string");
                }
                if matches!(op, Op::SetProp(_)) {
                    if stack < 2 {
                        return fail("stack underflow");
                    }
                    stack -= 2;
                } else if stack == 0 {
                    return fail("stack underflow");
                }
            }
            Op::Show => {
                if stack == 0 {
                    return fail("stack underflow");
                }
                stack -= 1;
            }
        }
    }
    if stack != 0 {
        return Err(vec![bad(
            module,
            &format!("function '{}' leaves values on the stack", function.name),
        )]);
    }
    Ok(())
}

fn bad(module: &Module, message: &str) -> Diagnostic {
    Diagnostic {
        code: "CHC204",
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
