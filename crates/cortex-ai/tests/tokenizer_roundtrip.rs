use cortex_ai::train_tokenizer;

fn roundtrip(tokenizer: &cortex_ai::Tokenizer, text: &str) -> Result<String, String> {
    let ids = tokenizer
        .encode(text, false)
        .map_err(|error| format!("encode failed for {text:?}: {error}"))?;
    tokenizer
        .decode(ids.get_ids(), true)
        .map_err(|error| format!("decode failed for {text:?}: {error}"))
}

#[test]
fn every_scalar_value_roundtrips() {
    let tokenizer =
        train_tokenizer("Cairo is the capital of Egypt. مرحبا بالعالم. 🐄", 300).unwrap();
    for code in 0..=0x10FFFF {
        let Some(character) = char::from_u32(code) else {
            continue;
        };
        let text = character.to_string();
        let decoded = roundtrip(&tokenizer, &text).unwrap();
        assert_eq!(decoded, text, "U+{code:04X} changed");
    }
}

#[test]
fn special_tokens_in_input_roundtrip() {
    let tokenizer =
        train_tokenizer("Cairo is the capital of Egypt. مرحبا بالعالم. 🐄", 300).unwrap();
    for text in [
        "<unk>",
        "<bos>",
        "<eos>",
        "<pad>",
        "a <unk> b",
        "a <bos> b",
        "a <eos> b",
        "a <pad> b",
    ] {
        let decoded = roundtrip(&tokenizer, text).unwrap();
        assert_eq!(decoded, text, "{text:?} changed");
    }
}
