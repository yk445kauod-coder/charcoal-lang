#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(source) = std::str::from_utf8(data) {
        let lexed = charcoal_syntax::lexer::lex(source, 0);
        let parsed = charcoal_syntax::parser::parse(lexed.tokens, 0);
        if let Ok(module) = charcoal_bytecode::compile(&parsed.program, "fuzz") {
            let _ = charcoal_bytecode::verify(&module);
        }
    }
});
