#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(module) = charcoal_bytecode::deserialize(data) {
        let _ = charcoal_bytecode::verify(&module);
    }
});
