#![no_main]

use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;

static TOKENIZER: OnceLock<cortex_ai::Tokenizer> = OnceLock::new();

fuzz_target!(|data: &[u8]| {
    if data.len() > 64 * 1024 {
        return;
    }
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let tokenizer = TOKENIZER.get_or_init(|| {
        cortex_ai::train_tokenizer("Cairo is the capital of Egypt. مرحبا بالعالم. 🐄", 300)
            .expect("tokenizer")
    });
    let encoding = tokenizer.encode(text, false).expect("encode");
    let decoded = tokenizer.decode(encoding.get_ids(), true).expect("decode");
    assert_eq!(decoded, text, "tokenizer round-trip changed the input");
});
