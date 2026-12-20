use std::time::{Duration, Instant};

use cortex_bytecode::{Constant, FunctionProto, Module, Op, verify};
use cortex_vm::{Host, Vm};

struct NullHost;

impl Host for NullHost {
    fn write(&mut self, _text: &str) {}

    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

#[test]
fn verified_random_programs_do_not_panic_the_vm() {
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as u32
    };
    let mut accepted = 0;
    for _ in 0..256 {
        let length = (next() % 20) as usize + 1;
        let mut code = Vec::with_capacity(length);
        for _ in 0..length.saturating_sub(1) {
            let op = match next() % 20 {
                0 => Op::Const(next() % 4),
                1 => Op::Null,
                2 => Op::True,
                3 => Op::False,
                4 => Op::GetLocal((next() % 6) as u16),
                5 => Op::SetLocal((next() % 6) as u16),
                6 => Op::GetGlobal(next() % 2),
                7 => Op::SetGlobal(next() % 2),
                8 => Op::Pop,
                9 => Op::Dup,
                10 => Op::Add,
                11 => Op::Eq,
                12 => Op::Lt,
                13 => Op::Jump(next() % 24),
                14 => Op::JumpIfFalse(next() % 24),
                15 => Op::MakeList((next() % 3) as u16),
                16 => Op::MakeDict((next() % 3) as u16),
                17 => Op::Index,
                18 => Op::SetIndex,
                _ => Op::Show,
            };
            code.push(op);
        }
        code.push(Op::Return);
        let module = Module {
            name: "fuzz".into(),
            globals: vec!["a".into(), "b".into()],
            main: 0,
            functions: vec![FunctionProto {
                name: "main".into(),
                arity: 0,
                param_names: Vec::new(),
                variadic: false,
                defaults: Vec::new(),
                locals: 6,
                constants: vec![
                    Constant::Int(1),
                    Constant::Str("p".into()),
                    Constant::Str("len".into()),
                    Constant::Null,
                ],
                code: code.clone(),
                lines: vec![1; code.len()],
            }],
        };
        if verify(&module).is_ok() {
            accepted += 1;
            let mut vm = Vm::new(module, Box::new(NullHost));
            vm.set_deadline(Some(Instant::now() + Duration::from_millis(50)));
            let _ = vm.run();
        }
    }
    assert!(accepted > 0, "no random program passed verification");
}
