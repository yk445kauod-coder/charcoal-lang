#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(source) = std::str::from_utf8(data) {
        let lexed = epp_syntax::lexer::lex(source, 0);
        let parsed = epp_syntax::parser::parse(lexed.tokens, 0);
        if let Ok(module) = epp_bytecode::compile(&parsed.program, "fuzz") {
            let _ = epp_bytecode::verify(&module);
        }
    }
});
