#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(source) = std::str::from_utf8(data) {
        let lexed = charcoal_syntax::lexer::lex(source, 0);
        let _ = charcoal_syntax::parser::parse(lexed.tokens, 0);
    }
});
