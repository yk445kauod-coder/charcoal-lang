use cortex_bytecode::{Constant, FunctionProto, Module, Op, deserialize, serialize, verify};

fn sample() -> Module {
    Module {
        name: "fuzz".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![Constant::Int(1)],
            code: vec![Op::Const(0), Op::Return],
            lines: vec![1, 1],
        }],
    }
}

#[test]
fn rejects_a_tampered_checksum() {
    let mut bytes = serialize(&sample());
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    assert!(deserialize(&bytes).is_err());
}

#[test]
fn rejects_truncated_bytecode() {
    let bytes = serialize(&sample());
    for length in 0..bytes.len() {
        assert!(deserialize(&bytes[..length]).is_err());
    }
}

#[test]
fn arbitrary_bytes_never_panic_the_deserializer() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for length in 0..2048usize {
        let mut bytes = Vec::with_capacity(length);
        for _ in 0..length {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            bytes.push((state >> 33) as u8);
        }
        let _ = deserialize(&bytes);
    }
}

#[test]
fn arbitrary_opcode_streams_never_panic_the_verifier() {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as u32
    };
    for _ in 0..512 {
        let length = (next() % 24) as usize + 1;
        let mut code = Vec::with_capacity(length);
        for _ in 0..length {
            let op = match next() % 12 {
                0 => Op::Const(next() % 4),
                1 => Op::GetLocal((next() % 6) as u16),
                2 => Op::SetLocal((next() % 6) as u16),
                3 => Op::Jump(next() % 30),
                4 => Op::JumpIfFalse(next() % 30),
                5 => Op::TryBegin(next() % 30),
                6 => Op::TryEnd,
                7 => Op::Call((next() % 5) as u8),
                8 => Op::MakeList((next() % 5) as u16),
                9 => Op::MakeDict((next() % 5) as u16),
                10 => Op::GetProp(next() % 4),
                _ => Op::Return,
            };
            code.push(op);
        }
        let module = Module {
            name: "fuzz".into(),
            globals: vec!["x".into()],
            main: 0,
            functions: vec![FunctionProto {
                name: "main".into(),
                arity: 0,
                param_names: Vec::new(),
                variadic: false,
                defaults: Vec::new(),
                locals: 4,
                constants: vec![Constant::Int(0), Constant::Str("p".into())],
                code: code.clone(),
                lines: vec![1; code.len()],
            }],
        };
        let _ = verify(&module);
    }
}
