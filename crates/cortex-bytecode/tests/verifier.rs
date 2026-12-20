use cortex_bytecode::{Constant, FunctionProto, Module, Op, deserialize, serialize, verify};

#[test]
fn rejects_stack_underflow() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![],
            code: vec![Op::Add, Op::Return],
            lines: vec![1, 1],
        }],
    };
    let errs = verify(&module).unwrap_err();
    assert_eq!(errs[0].code, "CTX204");
}

#[test]
fn rejects_bad_jump_target() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![],
            code: vec![Op::Jump(99), Op::Return],
            lines: vec![1, 1],
        }],
    };
    assert_eq!(verify(&module).unwrap_err()[0].code, "CTX204");
}

#[test]
fn accepts_a_valid_module() {
    let module = Module {
        name: "t".into(),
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
    };
    assert!(verify(&module).is_ok());
}

#[test]
fn serialization_round_trips() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![Constant::Str("مرحبا".into())],
            code: vec![Op::Const(0), Op::Return],
            lines: vec![1, 1],
        }],
    };
    let bytes = serialize(&module);
    let back = deserialize(&bytes).unwrap();
    assert_eq!(back.name, "t");
    assert!(verify(&back).is_ok());
}

#[test]
fn accepts_make_class_stack_effect() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![Constant::Str("A".into()), Constant::Str("f".into())],
            code: vec![
                Op::Null,
                Op::Const(1),
                Op::MakeFunction(0),
                Op::MakeClass(0, 1),
                Op::Return,
            ],
            lines: vec![1, 1, 1, 1, 1],
        }],
    };
    assert!(verify(&module).is_ok());
    let back = deserialize(&serialize(&module)).unwrap();
    assert_eq!(back, module);
}

#[test]
fn rejects_branch_with_inconsistent_stack_depth() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![Constant::Int(0)],
            code: vec![Op::Const(0), Op::JumpIfFalse(2), Op::Return, Op::Return],
            lines: vec![1, 1, 1, 1],
        }],
    };
    assert_eq!(verify(&module).unwrap_err()[0].code, "CTX204");
}

#[test]
fn rejects_try_end_without_an_active_handler() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![],
            code: vec![Op::TryEnd, Op::Null, Op::Return],
            lines: vec![1, 1, 1],
        }],
    };
    assert_eq!(verify(&module).unwrap_err()[0].code, "CTX204");
}

#[test]
fn rejects_try_target_that_is_not_a_catch_value() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![],
            code: vec![Op::TryBegin(2), Op::Null, Op::Return],
            lines: vec![1, 1, 1],
        }],
    };
    assert_eq!(verify(&module).unwrap_err()[0].code, "CTX204");
}

#[test]
fn rejects_a_try_body_that_drops_below_the_handler_depth() {
    let module = Module {
        name: "t".into(),
        globals: vec![],
        main: 0,
        functions: vec![FunctionProto {
            name: "main".into(),
            arity: 0,
            param_names: Vec::new(),
            variadic: false,
            defaults: Vec::new(),
            locals: 0,
            constants: vec![Constant::Int(0)],
            code: vec![
                Op::Const(0),
                Op::TryBegin(3),
                Op::Pop,
                Op::CatchValue,
                Op::Pop,
                Op::Return,
            ],
            lines: vec![1, 1, 1, 1, 1, 1],
        }],
    };
    assert_eq!(verify(&module).unwrap_err()[0].code, "CTX204");
}
