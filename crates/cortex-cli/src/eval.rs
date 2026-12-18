//! Small expression evaluator used by the debugger and DAP adapter.
//!
//! It intentionally supports a safe subset of Cortex expressions: literals,
//! globals, `local_N`/`$N` slots, arithmetic, comparisons and boolean
//! operators. Calls, indexing and member access are left to the running VM.

use std::cmp::Ordering;
use std::fmt;

use cortex_vm::{Object, Value, Vm};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalError {
    pub message: String,
}

impl EvalError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for EvalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for EvalError {}

#[derive(Debug, Clone)]
pub struct ParsedExpression {
    root: Expr,
}

#[derive(Debug, Clone)]
enum Expr {
    Literal(Literal),
    Name(Name),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}

#[derive(Debug, Clone)]
enum Literal {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

#[derive(Debug, Clone)]
enum Name {
    Global(String),
    Local(usize),
}

#[derive(Debug, Clone, Copy)]
enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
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
}

pub fn parse_expression(text: &str) -> Result<ParsedExpression, EvalError> {
    let mut parser = Parser::new(text);
    let root = parser.parse_expression()?;
    parser.skip_whitespace();
    if parser.peek().is_some() {
        return Err(EvalError::new(format!(
            "unexpected input at byte {}",
            parser.pos
        )));
    }
    Ok(ParsedExpression { root })
}

pub fn evaluate_condition(vm: &mut Vm, expression: &ParsedExpression) -> Result<bool, EvalError> {
    let value = evaluate(vm, &expression.root)?;
    Ok(value.truthy(vm))
}

pub fn evaluate_text(vm: &mut Vm, text: &str) -> Result<Value, EvalError> {
    let expression = parse_expression(text)?;
    evaluate(vm, &expression.root)?.into_value(vm)
}

pub fn evaluate_display(vm: &mut Vm, text: &str) -> Result<(String, &'static str), EvalError> {
    let expression = parse_expression(text)?;
    let value = evaluate(vm, &expression.root)?.into_value(vm)?;
    Ok((vm.value_to_string(value), vm.type_name(value)))
}

fn evaluate(vm: &mut Vm, expression: &Expr) -> Result<EvalValue, EvalError> {
    match expression {
        Expr::Literal(literal) => Ok(match literal {
            Literal::Null => EvalValue::Null,
            Literal::Bool(value) => EvalValue::Bool(*value),
            Literal::Int(value) => EvalValue::Int(*value),
            Literal::Float(value) => EvalValue::Float(*value),
            Literal::Str(value) => EvalValue::Str(value.clone()),
        }),
        Expr::Name(name) => {
            let value = match name {
                Name::Global(name) => vm
                    .global_value(name)
                    .ok_or_else(|| EvalError::new(format!("unknown global '{name}'")))?,
                Name::Local(index) => vm
                    .local_value(*index)
                    .ok_or_else(|| EvalError::new(format!("unknown local slot {index}")))?,
            };
            Ok(EvalValue::from_value(vm, value))
        }
        Expr::Unary { op, operand } => {
            let value = evaluate(vm, operand)?;
            match op {
                UnaryOp::Not => Ok(EvalValue::Bool(!value.truthy(vm))),
                UnaryOp::Neg => match value {
                    EvalValue::Int(value) => value
                        .checked_neg()
                        .map(EvalValue::Int)
                        .ok_or_else(|| EvalError::new("integer overflow")),
                    EvalValue::Float(value) => Ok(EvalValue::Float(-value)),
                    _ => Err(EvalError::new("unary '-' needs a number")),
                },
            }
        }
        Expr::Binary { op, left, right } => {
            let left = evaluate(vm, left)?;
            match op {
                BinaryOp::And => {
                    if left.truthy(vm) {
                        evaluate(vm, right)
                    } else {
                        Ok(left)
                    }
                }
                BinaryOp::Or => {
                    if left.truthy(vm) {
                        Ok(left)
                    } else {
                        evaluate(vm, right)
                    }
                }
                _ => {
                    let right = evaluate(vm, right)?;
                    binary(vm, *op, left, right)
                }
            }
        }
    }
}

fn binary(
    vm: &mut Vm,
    op: BinaryOp,
    left: EvalValue,
    right: EvalValue,
) -> Result<EvalValue, EvalError> {
    match op {
        BinaryOp::Eq => Ok(EvalValue::Bool(equal(vm, &left, &right))),
        BinaryOp::Ne => Ok(EvalValue::Bool(!equal(vm, &left, &right))),
        BinaryOp::In | BinaryOp::NotIn => {
            let found = match (left, right) {
                (EvalValue::Str(needle), EvalValue::Str(text)) => text.contains(&needle),
                (needle, EvalValue::Obj(container)) => {
                    let needle = needle.into_value(vm)?;
                    vm.contains(container, needle)
                        .map_err(|error| EvalError::new(error.to_string()))?
                }
                _ => {
                    return Err(EvalError::new(
                        "'in' expects a list, dict or string on the right",
                    ));
                }
            };
            Ok(EvalValue::Bool(if op == BinaryOp::In {
                found
            } else {
                !found
            }))
        }
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            let ordering = compare(vm, &left, &right)?;
            let value = match op {
                BinaryOp::Lt => ordering == Ordering::Less,
                BinaryOp::Le => ordering != Ordering::Greater,
                BinaryOp::Gt => ordering == Ordering::Greater,
                BinaryOp::Ge => ordering != Ordering::Less,
                _ => unreachable!(),
            };
            Ok(EvalValue::Bool(value))
        }
        BinaryOp::Add => match (left, right) {
            (EvalValue::Int(left), EvalValue::Int(right)) => left
                .checked_add(right)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new("integer overflow")),
            (EvalValue::Float(left), EvalValue::Float(right)) => Ok(EvalValue::Float(left + right)),
            (EvalValue::Int(left), EvalValue::Float(right)) => {
                Ok(EvalValue::Float(left as f64 + right))
            }
            (EvalValue::Float(left), EvalValue::Int(right)) => {
                Ok(EvalValue::Float(left + right as f64))
            }
            (EvalValue::Str(left), EvalValue::Str(right)) => {
                Ok(EvalValue::Str(format!("{left}{right}")))
            }
            _ => Err(EvalError::new("'+' needs two numbers or two strings")),
        },
        BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => {
            numeric(vm, op, left, right)
        }
        BinaryOp::And | BinaryOp::Or => unreachable!(),
    }
}

fn numeric(
    _vm: &mut Vm,
    op: BinaryOp,
    left: EvalValue,
    right: EvalValue,
) -> Result<EvalValue, EvalError> {
    match (left, right) {
        (EvalValue::Int(left), EvalValue::Int(right)) => match op {
            BinaryOp::Sub => left
                .checked_sub(right)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new("integer overflow")),
            BinaryOp::Mul => left
                .checked_mul(right)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new("integer overflow")),
            BinaryOp::Div => left
                .checked_div(right)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new("division by zero or integer overflow")),
            BinaryOp::Mod => left
                .checked_rem(right)
                .map(EvalValue::Int)
                .ok_or_else(|| EvalError::new("division by zero or integer overflow")),
            _ => unreachable!(),
        },
        (left, right) => {
            let left = left.as_float()?;
            let right = right.as_float()?;
            let value = match op {
                BinaryOp::Sub => left - right,
                BinaryOp::Mul => left * right,
                BinaryOp::Div => left / right,
                BinaryOp::Mod => left % right,
                _ => unreachable!(),
            };
            Ok(EvalValue::Float(value))
        }
    }
}

fn equal(vm: &Vm, left: &EvalValue, right: &EvalValue) -> bool {
    match (left, right) {
        (EvalValue::Null, EvalValue::Null) => true,
        (EvalValue::Bool(left), EvalValue::Bool(right)) => left == right,
        (EvalValue::Int(left), EvalValue::Int(right)) => left == right,
        (EvalValue::Float(left), EvalValue::Float(right)) => left == right,
        (EvalValue::Int(left), EvalValue::Float(right)) => *left as f64 == *right,
        (EvalValue::Float(left), EvalValue::Int(right)) => *left == *right as f64,
        (EvalValue::Str(left), EvalValue::Str(right)) => left == right,
        (EvalValue::Obj(left), EvalValue::Obj(right)) => vm.values_equal(*left, *right),
        _ => false,
    }
}

fn compare(vm: &Vm, left: &EvalValue, right: &EvalValue) -> Result<Ordering, EvalError> {
    match (left, right) {
        (EvalValue::Int(left), EvalValue::Int(right)) => Ok(left.cmp(right)),
        (EvalValue::Float(left), EvalValue::Float(right)) => left
            .partial_cmp(right)
            .ok_or_else(|| EvalError::new("NaN is not orderable")),
        (EvalValue::Int(left), EvalValue::Float(right)) => (*left as f64)
            .partial_cmp(right)
            .ok_or_else(|| EvalError::new("NaN is not orderable")),
        (EvalValue::Float(left), EvalValue::Int(right)) => left
            .partial_cmp(&(*right as f64))
            .ok_or_else(|| EvalError::new("NaN is not orderable")),
        (EvalValue::Str(left), EvalValue::Str(right)) => Ok(left.cmp(right)),
        (EvalValue::Obj(left), EvalValue::Obj(right)) => match (left, right) {
            (Value::Obj(left), Value::Obj(right)) => {
                match (vm.heap_get(*left), vm.heap_get(*right)) {
                    (Object::Str(left), Object::Str(right)) => Ok(left.cmp(right)),
                    _ => Err(EvalError::new("values are not orderable")),
                }
            }
            _ => Err(EvalError::new("values are not orderable")),
        },
        _ => Err(EvalError::new("values are not orderable")),
    }
}

#[derive(Debug, Clone)]
enum EvalValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Obj(Value),
}

impl EvalValue {
    fn from_value(vm: &Vm, value: Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Bool(value),
            Value::Int(value) => Self::Int(value),
            Value::Float(value) => Self::Float(value),
            Value::Obj(id) => match vm.heap_get(id) {
                Object::Str(text) => Self::Str(text.clone()),
                _ => Self::Obj(value),
            },
        }
    }

    fn truthy(&self, vm: &Vm) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Int(value) => *value != 0,
            Self::Float(value) => *value != 0.0,
            Self::Str(value) => !value.is_empty(),
            Self::Obj(value) => vm.is_truthy(*value),
        }
    }

    fn as_float(&self) -> Result<f64, EvalError> {
        match self {
            Self::Int(value) => Ok(*value as f64),
            Self::Float(value) => Ok(*value),
            _ => Err(EvalError::new("expected a number")),
        }
    }

    fn into_value(self, vm: &mut Vm) -> Result<Value, EvalError> {
        Ok(match self {
            Self::Null => Value::Null,
            Self::Bool(value) => Value::Bool(value),
            Self::Int(value) => Value::Int(value),
            Self::Float(value) => Value::Float(value),
            Self::Str(value) => vm.alloc_string(value),
            Self::Obj(value) => value,
        })
    }
}

struct Parser<'a> {
    text: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            pos: 0,
        }
    }

    fn parse_expression(&mut self) -> Result<Expr, EvalError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_and()?;
        loop {
            if self.eat_word("or") || self.eat_operator("||") {
                let right = self.parse_and()?;
                left = Expr::Binary {
                    op: BinaryOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                return Ok(left);
            }
        }
    }

    fn parse_and(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_not()?;
        loop {
            if self.eat_word("and") || self.eat_operator("&&") {
                let right = self.parse_not()?;
                left = Expr::Binary {
                    op: BinaryOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                return Ok(left);
            }
        }
    }

    fn parse_not(&mut self) -> Result<Expr, EvalError> {
        if self.eat_word("not") || self.eat_operator("!") {
            let operand = self.parse_not()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Not,
                operand: Box::new(operand),
            });
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, EvalError> {
        let left = self.parse_additive()?;
        let op = if self.eat_operator("==") {
            Some(BinaryOp::Eq)
        } else if self.eat_operator("!=") {
            Some(BinaryOp::Ne)
        } else if self.eat_operator("<=") {
            Some(BinaryOp::Le)
        } else if self.eat_operator(">=") {
            Some(BinaryOp::Ge)
        } else if self.eat_operator("<") {
            Some(BinaryOp::Lt)
        } else if self.eat_operator(">") {
            Some(BinaryOp::Gt)
        } else if self.eat_word("not") && self.eat_word("in") {
            Some(BinaryOp::NotIn)
        } else if self.eat_word("in") {
            Some(BinaryOp::In)
        } else {
            None
        };
        let Some(op) = op else {
            return Ok(left);
        };
        let right = self.parse_additive()?;
        Ok(Expr::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn parse_additive(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = if self.eat_operator("+") {
                Some(BinaryOp::Add)
            } else if self.eat_operator("-") {
                Some(BinaryOp::Sub)
            } else {
                None
            };
            let Some(op) = op else {
                return Ok(left);
            };
            let right = self.parse_multiplicative()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, EvalError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = if self.eat_operator("*") {
                Some(BinaryOp::Mul)
            } else if self.eat_operator("/") {
                Some(BinaryOp::Div)
            } else if self.eat_operator("%") {
                Some(BinaryOp::Mod)
            } else {
                None
            };
            let Some(op) = op else {
                return Ok(left);
            };
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn parse_unary(&mut self) -> Result<Expr, EvalError> {
        if self.eat_operator("-") {
            let operand = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Neg,
                operand: Box::new(operand),
            });
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, EvalError> {
        self.skip_whitespace();
        if self.eat_operator("(") {
            let expression = self.parse_expression()?;
            if !self.eat_operator(")") {
                return Err(EvalError::new("expected ')'"));
            }
            return Ok(expression);
        }
        if self.peek() == Some(b'"') {
            return Ok(Expr::Literal(Literal::Str(self.parse_string()?)));
        }
        if self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            return self.parse_number();
        }
        if self.peek() == Some(b'$') {
            self.pos += 1;
            return Ok(Expr::Name(Name::Local(self.parse_index()?)));
        }
        if self.peek().is_some_and(is_ident_start) {
            let word = self.parse_word();
            return Ok(match word.as_str() {
                "true" => Expr::Literal(Literal::Bool(true)),
                "false" => Expr::Literal(Literal::Bool(false)),
                "null" => Expr::Literal(Literal::Null),
                _ => {
                    if let Some(index) = word
                        .strip_prefix("local_")
                        .and_then(|text| text.parse().ok())
                    {
                        Expr::Name(Name::Local(index))
                    } else {
                        Expr::Name(Name::Global(word))
                    }
                }
            });
        }
        Err(EvalError::new(format!(
            "expected an expression at byte {}",
            self.pos
        )))
    }

    fn parse_number(&mut self) -> Result<Expr, EvalError> {
        let start = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.pos += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.')
            && self
                .text
                .get(self.pos + 1)
                .is_some_and(|byte| byte.is_ascii_digit())
        {
            is_float = true;
            self.pos += 1;
            while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.text[start..self.pos])
            .map_err(|_| EvalError::new("invalid number"))?;
        if is_float {
            text.parse::<f64>()
                .map(|value| Expr::Literal(Literal::Float(value)))
                .map_err(|_| EvalError::new("invalid float"))
        } else {
            text.parse::<i64>()
                .map(|value| Expr::Literal(Literal::Int(value)))
                .map_err(|_| EvalError::new("integer literal is out of range"))
        }
    }

    fn parse_index(&mut self) -> Result<usize, EvalError> {
        let start = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.pos += 1;
        }
        std::str::from_utf8(&self.text[start..self.pos])
            .ok()
            .and_then(|text| text.parse().ok())
            .ok_or_else(|| EvalError::new("expected a local slot number"))
    }

    fn parse_string(&mut self) -> Result<String, EvalError> {
        self.pos += 1;
        let mut text = String::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(EvalError::new("unterminated string"));
            };
            self.pos += 1;
            match byte {
                b'"' => return Ok(text),
                b'\\' => {
                    let Some(escaped) = self.peek() else {
                        return Err(EvalError::new("unterminated escape"));
                    };
                    self.pos += 1;
                    text.push(match escaped {
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'0' => '\0',
                        b'"' => '"',
                        b'\\' => '\\',
                        other => other as char,
                    });
                }
                other if other < 0x80 => text.push(other as char),
                other => {
                    let start = self.pos - 1;
                    let width = utf8_width(other);
                    let end = start + width;
                    let Some(bytes) = self.text.get(start..end) else {
                        return Err(EvalError::new("invalid UTF-8 in string"));
                    };
                    let Some(character) = std::str::from_utf8(bytes)
                        .ok()
                        .and_then(|text| text.chars().next())
                    else {
                        return Err(EvalError::new("invalid UTF-8 in string"));
                    };
                    self.pos = end;
                    text.push(character);
                }
            }
        }
    }

    fn parse_word(&mut self) -> String {
        let start = self.pos;
        while self.peek().is_some_and(is_ident_continue) {
            self.pos += 1;
        }
        String::from_utf8_lossy(&self.text[start..self.pos]).into_owned()
    }

    fn eat_word(&mut self, word: &str) -> bool {
        self.skip_whitespace();
        let start = self.pos;
        if !self.text[start..].starts_with(word.as_bytes()) {
            return false;
        }
        let end = start + word.len();
        if self
            .text
            .get(end)
            .is_some_and(|byte| is_ident_continue(*byte))
        {
            return false;
        }
        self.pos = end;
        true
    }

    fn eat_operator(&mut self, operator: &str) -> bool {
        self.skip_whitespace();
        if self.text[self.pos..].starts_with(operator.as_bytes()) {
            self.pos += operator.len();
            true
        } else {
            false
        }
    }

    fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.pos).copied()
    }
}

fn utf8_width(byte: u8) -> usize {
    match byte {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_runtime::{compile_source, new_vm};

    struct NullHost;

    impl cortex_vm::Host for NullHost {
        fn write(&mut self, _text: &str) {}

        fn read_line(&mut self, _prompt: &str) -> Option<String> {
            None
        }
    }

    fn run(source: &str) -> Vm {
        let module = compile_source(source, "eval.cortex").unwrap();
        let mut vm = new_vm(module, Box::new(NullHost));
        vm.run().unwrap();
        vm
    }

    fn display(vm: &mut Vm, expression: &str) -> String {
        evaluate_display(vm, expression).unwrap().0
    }

    #[test]
    fn evaluates_globals_and_arithmetic() {
        let mut vm = run("x = 5\ny = 2\n");
        assert_eq!(display(&mut vm, "x * 2 + y"), "12");
        assert_eq!(display(&mut vm, "(x + y) * 3"), "21");
        assert_eq!(display(&mut vm, "-x"), "-5");
    }

    #[test]
    fn evaluates_strings_and_comparisons() {
        let mut vm = run("name = \"مرحبا\"\n");
        assert_eq!(display(&mut vm, "name + \"!\""), "مرحبا!");
        assert_eq!(display(&mut vm, "name == \"مرحبا\""), "true");
        assert_eq!(display(&mut vm, "name != \"x\""), "true");
        assert_eq!(display(&mut vm, "name < \"ن\""), "true");
    }

    #[test]
    fn short_circuits_boolean_operators() {
        let mut vm = run("ok = true\n");
        assert_eq!(display(&mut vm, "false and missing"), "false");
        assert_eq!(display(&mut vm, "ok and 1 + 1 == 2"), "true");
        assert_eq!(display(&mut vm, "true or missing"), "true");
    }

    #[test]
    fn rejects_unknown_names_and_bad_syntax() {
        let mut vm = run("x = 1\n");
        assert!(evaluate_text(&mut vm, "missing").is_err());
        assert!(parse_expression("x +").is_err());
        assert!(parse_expression("(x").is_err());
    }
}
