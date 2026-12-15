#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(source) = std::str::from_utf8(data) {
        let lexed = cortex_syntax::lexer::lex(source, 0);
        let parsed = cortex_syntax::parser::parse(lexed.tokens, 0);
        if let Ok(module) = cortex_bytecode::compile(&parsed.program, "fuzz") {
            let _ = cortex_bytecode::verify(&module);
        }
    }
});
