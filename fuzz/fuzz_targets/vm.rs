#![no_main]

use charcoal_vm::{Host, Vm};
use libfuzzer_sys::fuzz_target;

struct NullHost;

impl Host for NullHost {
    fn write(&mut self, _text: &str) {}

    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(module) = charcoal_bytecode::deserialize(data) else {
        return;
    };
    if charcoal_bytecode::verify(&module).is_err() {
        return;
    }
    let mut vm = Vm::new(module, Box::new(NullHost));
    vm.set_fuel(10_000);
    let _ = vm.run();
});
