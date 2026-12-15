#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(module) = cortex_bytecode::deserialize(data) {
        let _ = cortex_bytecode::verify(&module);
    }
});
