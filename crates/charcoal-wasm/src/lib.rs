//! WebAssembly runner for compiled CharCoal bytecode.
//!
//! The native toolchain compiles `.coal` to bytecode; this crate only embeds
//! the VM and standard library so browsers can run that bytecode without a
//! second language runtime.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Mutex;

use charcoal_std::Stdlib;
use charcoal_vm::{Host, RuntimeError, Vm};

struct CaptureHost {
    out: Rc<RefCell<String>>,
    input: Rc<RefCell<VecDeque<String>>>,
}

impl Host for CaptureHost {
    fn write(&mut self, text: &str) {
        self.out.borrow_mut().push_str(text);
    }

    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        self.input.borrow_mut().pop_front()
    }
}

static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static INPUT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

fn run_bytes(bytes: &[u8]) -> String {
    let input = std::mem::take(&mut *INPUT.lock().expect("input lock"));
    run_bytes_with_input(bytes, input)
}

fn run_bytes_with_input(bytes: &[u8], input: VecDeque<String>) -> String {
    let module = match charcoal_bytecode::deserialize(bytes) {
        Ok(module) => module,
        Err(diagnostics) => {
            return diagnostics
                .iter()
                .map(|diagnostic| diagnostic.message_en.as_str())
                .collect::<Vec<_>>()
                .join("\n");
        }
    };
    if let Err(diagnostics) = charcoal_bytecode::verify(&module) {
        return diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message_en.as_str())
            .collect::<Vec<_>>()
            .join("\n");
    }
    let host = CaptureHost {
        out: Rc::new(RefCell::new(String::new())),
        input: Rc::new(RefCell::new(input)),
    };
    let output = host.out.clone();
    let mut vm = Vm::new(module, Box::new(host));
    Stdlib::install(&mut vm);
    match vm.run() {
        Ok(_) => output.borrow().clone(),
        Err(error) => {
            let mut text = output.borrow().clone();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&format_error(&error));
            text
        }
    }
}

fn format_error(error: &RuntimeError) -> String {
    format!("{}: {} (line {})", error.code, error.message_en, error.line)
}

#[unsafe(no_mangle)]
pub extern "C" fn charcoal_alloc(len: usize) -> *mut u8 {
    let mut bytes = Vec::<u8>::with_capacity(len);
    let pointer = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    pointer
}

/// Releases a buffer returned by [`charcoal_alloc`].
///
/// # Safety
///
/// `pointer` and `len` must come from the same `charcoal_alloc` call, and the
/// buffer must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn charcoal_dealloc(pointer: *mut u8, len: usize) {
    if !pointer.is_null() {
        unsafe {
            drop(Vec::from_raw_parts(pointer, len, len));
        }
    }
}

/// Queues one line of input for the next [`charcoal_run`] call.
///
/// # Safety
///
/// `pointer` must point to at least `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn charcoal_push_input(pointer: *const u8, len: usize) -> i32 {
    if pointer.is_null() {
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    match std::str::from_utf8(bytes) {
        Ok(text) => {
            INPUT
                .lock()
                .expect("input lock")
                .push_back(text.to_string());
            0
        }
        Err(_) => 1,
    }
}

/// Runs serialized bytecode from a caller-owned buffer.
///
/// # Safety
///
/// `pointer` must point to at least `len` readable bytes for the duration of
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn charcoal_run(pointer: *const u8, len: usize) -> i32 {
    if pointer.is_null() {
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    let text = run_bytes(bytes);
    *OUTPUT.lock().expect("output lock") = text.into_bytes();
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn charcoal_output_ptr() -> *const u8 {
    OUTPUT.lock().expect("output lock").as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn charcoal_output_len() -> usize {
    OUTPUT.lock().expect("output lock").len()
}

#[cfg(test)]
mod tests {
    use super::{run_bytes, run_bytes_with_input};
    use std::collections::VecDeque;

    #[test]
    fn runs_serialized_bytecode_and_captures_output() {
        let module =
            charcoal_runtime::compile_source("show \"hello\"\nshow str(2 + 3)\n", "test.coal")
                .expect("compile");
        let bytes = charcoal_bytecode::serialize(&module);
        assert_eq!(run_bytes(&bytes), "hello\n5\n");
    }

    #[test]
    fn reads_queued_input() {
        let module =
            charcoal_runtime::compile_source("name = read_line()\nshow name\n", "test.coal")
                .expect("compile");
        let bytes = charcoal_bytecode::serialize(&module);
        let input = VecDeque::from(["Ali".to_string()]);
        assert_eq!(run_bytes_with_input(&bytes, input), "Ali\n");
    }

    #[test]
    fn reports_invalid_bytecode() {
        assert!(!run_bytes(&[0, 1, 2]).is_empty());
    }
}
