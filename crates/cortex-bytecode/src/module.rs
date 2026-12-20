use cortex_syntax::{Diagnostic, Severity, Span};

use crate::op::{Constant, Op};

pub const MAGIC: &[u8; 8] = b"CORTEX\0\0";
pub const VERSION: u16 = 6;

/// The line table packs a line and a 1-based column into one `u32` so the
/// on-disk bytecode format stays compatible with older artifacts. Older tables
/// contain a bare line number, which unpacks to column 1.
const COLUMN_SHIFT: u32 = 20;
const LINE_MASK: u32 = (1 << COLUMN_SHIFT) - 1;

pub fn pack_location(line: u32, column: u32) -> u32 {
    (line & LINE_MASK) | ((column.min(LINE_MASK)) << COLUMN_SHIFT)
}

pub fn unpack_location(location: u32) -> (u32, u32) {
    (
        location & LINE_MASK,
        ((location >> COLUMN_SHIFT) & LINE_MASK).max(1),
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionProto {
    pub name: String,
    pub arity: u8,
    pub param_names: Vec<String>,
    pub variadic: bool,
    pub defaults: Vec<Option<Constant>>,
    pub locals: u16,
    pub constants: Vec<Constant>,
    pub code: Vec<Op>,
    pub lines: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub name: String,
    pub globals: Vec<String>,
    pub functions: Vec<FunctionProto>,
    pub main: usize,
}

pub fn serialize(module: &Module) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u16(&mut out, VERSION);
    put_str(&mut out, &module.name);
    put_u32(&mut out, module.globals.len() as u32);
    for global in &module.globals {
        put_str(&mut out, global);
    }
    put_u32(&mut out, module.functions.len() as u32);
    for function in &module.functions {
        put_str(&mut out, &function.name);
        put_u16(&mut out, function.param_names.len() as u16);
        for name in &function.param_names {
            put_str(&mut out, name);
        }
        out.push(function.arity);
        out.push(u8::from(function.variadic));
        put_u16(&mut out, function.defaults.len() as u16);
        for default in &function.defaults {
            match default {
                Some(value) => {
                    out.push(1);
                    put_constant(&mut out, value);
                }
                None => out.push(0),
            }
        }
        put_u16(&mut out, function.locals);
        put_u32(&mut out, function.constants.len() as u32);
        for constant in &function.constants {
            put_constant(&mut out, constant);
        }
        put_u32(&mut out, function.code.len() as u32);
        for op in &function.code {
            put_op(&mut out, *op);
        }
        put_u32(&mut out, function.lines.len() as u32);
        for line in &function.lines {
            put_u32(&mut out, *line);
        }
    }
    put_u32(&mut out, module.main as u32);
    let checksum = blake3::hash(&out);
    out.extend_from_slice(checksum.as_bytes());
    out
}

pub fn deserialize(bytes: &[u8]) -> Result<Module, Vec<Diagnostic>> {
    let payload_end = bytes.len().checked_sub(32).ok_or_else(bad_bytes)?;
    let (payload, checksum) = bytes.split_at(payload_end);
    if blake3::hash(payload).as_bytes() != checksum {
        return Err(bad_bytes());
    }
    if payload.len() < MAGIC.len() + 2 {
        return Err(bad_bytes());
    }
    if &payload[..MAGIC.len()] != MAGIC {
        return Err(bad_bytes());
    }
    let mut reader = Reader {
        bytes: &payload[MAGIC.len()..],
        pos: 0,
    };
    if reader.u16() != Some(VERSION) {
        return Err(bad_bytes());
    }
    let module = (|| {
        let name = reader.string()?;
        let global_count = reader.u32()? as usize;
        if global_count > reader.remaining() / 4 {
            return None;
        }
        let mut globals = Vec::with_capacity(global_count);
        for _ in 0..global_count {
            globals.push(reader.string()?);
        }
        let function_count = reader.u32()? as usize;
        if function_count > reader.remaining() / 19 {
            return None;
        }
        let mut functions = Vec::with_capacity(function_count);
        for _ in 0..function_count {
            functions.push(read_function(&mut reader)?);
        }
        let main = reader.u32()? as usize;
        if reader.remaining() != 0 || main >= functions.len() {
            return None;
        }
        Some(Module {
            name,
            globals,
            functions,
            main,
        })
    })()
    .ok_or_else(bad_bytes)?;
    Ok(module)
}

fn read_function(reader: &mut Reader<'_>) -> Option<FunctionProto> {
    let name = reader.string()?;
    let param_count = reader.u16()? as usize;
    if param_count > reader.remaining() / 4 {
        return None;
    }
    let mut param_names = Vec::with_capacity(param_count);
    for _ in 0..param_count {
        param_names.push(reader.string()?);
    }
    let arity = reader.u8()?;
    let variadic = reader.u8()? != 0;
    let default_count = reader.u16()? as usize;
    if default_count > arity as usize {
        return None;
    }
    let mut defaults = Vec::with_capacity(default_count);
    for _ in 0..default_count {
        defaults.push(match reader.u8()? {
            0 => None,
            1 => Some(read_constant(reader)?),
            _ => return None,
        });
    }
    let locals = reader.u16()?;
    let constant_count = reader.u32()? as usize;
    if constant_count > reader.remaining() {
        return None;
    }
    let mut constants = Vec::with_capacity(constant_count);
    for _ in 0..constant_count {
        constants.push(read_constant(reader)?);
    }
    let code_count = reader.u32()? as usize;
    if code_count > reader.remaining() {
        return None;
    }
    let mut code = Vec::with_capacity(code_count);
    for _ in 0..code_count {
        code.push(read_op(reader)?);
    }
    let line_count = reader.u32()? as usize;
    if line_count != code_count || line_count > reader.remaining() / 4 {
        return None;
    }
    let mut lines = Vec::with_capacity(line_count);
    for _ in 0..line_count {
        lines.push(reader.u32()?);
    }
    if param_names.len() != arity as usize {
        return None;
    }
    Some(FunctionProto {
        name,
        arity,
        param_names,
        variadic,
        defaults,
        locals,
        constants,
        code,
        lines,
    })
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_str(out: &mut Vec<u8>, value: &str) {
    put_u32(out, value.len() as u32);
    out.extend_from_slice(value.as_bytes());
}

fn put_constant(out: &mut Vec<u8>, constant: &Constant) {
    match constant {
        Constant::Int(value) => {
            out.push(0);
            out.extend_from_slice(&value.to_le_bytes());
        }
        Constant::Float(value) => {
            out.push(1);
            out.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        Constant::Str(value) => {
            out.push(2);
            put_str(out, value);
        }
        Constant::Bool(value) => {
            out.push(3);
            out.push(u8::from(*value));
        }
        Constant::Null => out.push(4),
    }
}

fn read_constant(reader: &mut Reader<'_>) -> Option<Constant> {
    Some(match reader.u8()? {
        0 => Constant::Int(reader.i64()?),
        1 => Constant::Float(f64::from_bits(reader.u64()?)),
        2 => Constant::Str(reader.string()?),
        3 => Constant::Bool(reader.u8()? != 0),
        4 => Constant::Null,
        _ => return None,
    })
}

fn put_op(out: &mut Vec<u8>, op: Op) {
    match op {
        Op::Const(index) => {
            out.push(0);
            put_u32(out, index);
        }
        Op::Null => out.push(1),
        Op::True => out.push(2),
        Op::False => out.push(3),
        Op::GetLocal(index) => {
            out.push(4);
            put_u16(out, index);
        }
        Op::SetLocal(index) => {
            out.push(5);
            put_u16(out, index);
        }
        Op::GetGlobal(index) => {
            out.push(6);
            put_u32(out, index);
        }
        Op::SetGlobal(index) => {
            out.push(7);
            put_u32(out, index);
        }
        Op::Pop => out.push(8),
        Op::Dup => out.push(9),
        Op::Add => out.push(10),
        Op::Sub => out.push(11),
        Op::Mul => out.push(12),
        Op::Div => out.push(13),
        Op::FloorDiv => out.push(14),
        Op::Mod => out.push(15),
        Op::Pow => out.push(16),
        Op::MatMul => out.push(63),
        Op::Neg => out.push(17),
        Op::Not => out.push(18),
        Op::Eq => out.push(19),
        Op::Ne => out.push(20),
        Op::Lt => out.push(21),
        Op::Le => out.push(22),
        Op::Gt => out.push(23),
        Op::Ge => out.push(24),
        Op::Jump(target) => {
            out.push(25);
            put_u32(out, target);
        }
        Op::JumpIfFalse(target) => {
            out.push(26);
            put_u32(out, target);
        }
        Op::JumpIfTrue(target) => {
            out.push(27);
            put_u32(out, target);
        }
        Op::MakeFunction(index) => {
            out.push(28);
            put_u32(out, index);
        }
        Op::Call(argc) => {
            out.push(29);
            out.push(argc);
        }
        Op::CallKw(names, argc) => {
            out.push(61);
            put_u32(out, names);
            out.push(argc);
        }
        Op::Return => out.push(30),
        Op::MakeList(count) => {
            out.push(31);
            put_u16(out, count);
        }
        Op::MakeDict(count) => {
            out.push(32);
            put_u16(out, count);
        }
        Op::Index => out.push(33),
        Op::SetIndex => out.push(34),
        Op::UnpackCheck(count) => {
            out.push(62);
            put_u16(out, count);
        }
        Op::GetProp(name) => {
            out.push(35);
            put_u32(out, name);
        }
        Op::SetProp(name) => {
            out.push(36);
            put_u32(out, name);
        }
        Op::Show => out.push(37),
        Op::Input => out.push(38),
        Op::MakeClass(name, count) => {
            out.push(39);
            put_u32(out, name);
            put_u16(out, count);
        }
        Op::TryBegin(target) => {
            out.push(40);
            put_u32(out, target);
        }
        Op::TryEnd => out.push(41),
        Op::Throw => out.push(42),
        Op::CatchValue => out.push(43),
        Op::MakeAsyncFunction(index) => {
            out.push(44);
            put_u32(out, index);
        }
        Op::Await => out.push(45),
        Op::Iterate => out.push(46),
        Op::CheckInt => out.push(47),
        Op::MakeCell(index) => {
            out.push(48);
            put_u16(out, index);
        }
        Op::MakeClosure(index, count) => {
            out.push(49);
            put_u32(out, index);
            put_u16(out, count);
        }
        Op::MakeAsyncClosure(index, count) => {
            out.push(50);
            put_u32(out, index);
            put_u16(out, count);
        }
        Op::GetCell(index) => {
            out.push(51);
            put_u16(out, index);
        }
        Op::In => out.push(52),
        Op::NotIn => out.push(53),
        Op::CallMethod(name, argc) => {
            out.push(60);
            put_u32(out, name);
            out.push(argc);
        }
        Op::BitNot => out.push(54),
        Op::BitAnd => out.push(55),
        Op::BitOr => out.push(56),
        Op::BitXor => out.push(57),
        Op::Shl => out.push(58),
        Op::Shr => out.push(59),
    }
}

fn read_op(reader: &mut Reader<'_>) -> Option<Op> {
    Some(match reader.u8()? {
        0 => Op::Const(reader.u32()?),
        1 => Op::Null,
        2 => Op::True,
        3 => Op::False,
        4 => Op::GetLocal(reader.u16()?),
        5 => Op::SetLocal(reader.u16()?),
        6 => Op::GetGlobal(reader.u32()?),
        7 => Op::SetGlobal(reader.u32()?),
        8 => Op::Pop,
        9 => Op::Dup,
        10 => Op::Add,
        11 => Op::Sub,
        12 => Op::Mul,
        13 => Op::Div,
        14 => Op::FloorDiv,
        15 => Op::Mod,
        16 => Op::Pow,
        63 => Op::MatMul,
        17 => Op::Neg,
        18 => Op::Not,
        19 => Op::Eq,
        20 => Op::Ne,
        21 => Op::Lt,
        22 => Op::Le,
        23 => Op::Gt,
        24 => Op::Ge,
        25 => Op::Jump(reader.u32()?),
        26 => Op::JumpIfFalse(reader.u32()?),
        27 => Op::JumpIfTrue(reader.u32()?),
        28 => Op::MakeFunction(reader.u32()?),
        29 => Op::Call(reader.u8()?),
        30 => Op::Return,
        31 => Op::MakeList(reader.u16()?),
        32 => Op::MakeDict(reader.u16()?),
        33 => Op::Index,
        34 => Op::SetIndex,
        35 => Op::GetProp(reader.u32()?),
        36 => Op::SetProp(reader.u32()?),
        37 => Op::Show,
        38 => Op::Input,
        39 => Op::MakeClass(reader.u32()?, reader.u16()?),
        40 => Op::TryBegin(reader.u32()?),
        41 => Op::TryEnd,
        42 => Op::Throw,
        43 => Op::CatchValue,
        44 => Op::MakeAsyncFunction(reader.u32()?),
        45 => Op::Await,
        46 => Op::Iterate,
        47 => Op::CheckInt,
        48 => Op::MakeCell(reader.u16()?),
        49 => Op::MakeClosure(reader.u32()?, reader.u16()?),
        50 => Op::MakeAsyncClosure(reader.u32()?, reader.u16()?),
        51 => Op::GetCell(reader.u16()?),
        52 => Op::In,
        53 => Op::NotIn,
        54 => Op::BitNot,
        55 => Op::BitAnd,
        56 => Op::BitOr,
        57 => Op::BitXor,
        58 => Op::Shl,
        59 => Op::Shr,
        60 => Op::CallMethod(reader.u32()?, reader.u8()?),
        61 => Op::CallKw(reader.u32()?, reader.u8()?),
        62 => Op::UnpackCheck(reader.u16()?),
        _ => return None,
    })
}

fn bad_bytes() -> Vec<Diagnostic> {
    vec![Diagnostic {
        code: "CTX204",
        severity: Severity::Error,
        message_en: "malformed bytecode container".into(),
        message_ar: "ملف بايت كود غير صالح".into(),
        span: Span {
            source: 0,
            start: 0,
            end: 0,
        },
        line: None,
        hint: Some("expected a valid CORTEX container".into()),
    }]
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let end = self.pos.checked_add(count)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    fn string(&mut self) -> Option<String> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).ok()
    }
}
