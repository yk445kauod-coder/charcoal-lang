//! WebAssembly runner for compiled Cortex bytecode.
//!
//! The native toolchain compiles `.cortex` to bytecode; this crate only embeds
//! the VM and standard library so browsers can run that bytecode without a
//! second language runtime.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Mutex;

use cortex_vm::{Canvas, Host, RuntimeError, Vm, WebRequest};

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn js_web_render(pointer: *const u8, len: usize);
    fn js_web_title(pointer: *const u8, len: usize);
    fn js_web_css(pointer: *const u8, len: usize);
    fn js_web_route(out: *mut u8, cap: usize) -> usize;
    fn js_web_storage_get(key: *const u8, key_len: usize, out: *mut u8, cap: usize) -> i32;
    fn js_web_storage_set(key: *const u8, key_len: usize, value: *const u8, value_len: usize);
    fn js_web_fetch(
        url: *const u8,
        url_len: usize,
        ok: *const u8,
        ok_len: usize,
        err: *const u8,
        err_len: usize,
    );
    fn js_random_bytes(out: *mut u8, cap: usize) -> usize;
    fn js_web_request(
        method: *const u8,
        method_len: usize,
        url: *const u8,
        url_len: usize,
        headers: *const u8,
        headers_len: usize,
        body: *const u8,
        body_len: usize,
        timeout_ms: u32,
        ok: *const u8,
        ok_len: usize,
        err: *const u8,
        err_len: usize,
    );
}

thread_local! {
    static SESSION: RefCell<Option<(Vm, Rc<RefCell<String>>)>> = const { RefCell::new(None) };
}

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

    fn read_file(&mut self, _path: &str) -> Result<String, String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn write_file(&mut self, _path: &str, _contents: &str) -> Result<(), String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn append_file(&mut self, _path: &str, _contents: &str) -> Result<(), String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn file_exists(&self, _path: &str) -> bool {
        false
    }

    fn make_dir(&mut self, _path: &str) -> Result<(), String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn make_dir_all(&mut self, _path: &str) -> Result<(), String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn remove_file(&mut self, _path: &str) -> Result<(), String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn rename(&mut self, _from: &str, _to: &str) -> Result<(), String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn copy_file(&mut self, _from: &str, _to: &str) -> Result<(), String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn read_dir(&mut self, _path: &str) -> Result<Vec<String>, String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn stat(&self, _path: &str) -> Result<cortex_vm::FileStat, String> {
        Err("file I/O is not available in the browser".to_string())
    }

    fn env(&self, _name: &str) -> Option<String> {
        None
    }

    fn args(&self) -> Vec<String> {
        Vec::new()
    }

    #[cfg(target_arch = "wasm32")]
    fn random_bytes(&mut self, bytes: &mut [u8]) -> Result<(), String> {
        if bytes.is_empty() {
            return Ok(());
        }
        let count = unsafe { js_random_bytes(bytes.as_mut_ptr(), bytes.len()) };
        if count != bytes.len() {
            return Err("the browser CSPRNG returned an incomplete buffer".to_string());
        }
        Ok(())
    }

    fn sleep_ms(&mut self, _ms: u64) {}

    fn supports_web(&self) -> bool {
        cfg!(target_arch = "wasm32")
    }

    fn web_render(&mut self, html: &str) {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            js_web_render(html.as_ptr(), html.len());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = html;
        }
    }

    fn web_title(&mut self, title: &str) {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            js_web_title(title.as_ptr(), title.len());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = title;
        }
    }

    fn web_css(&mut self, css: &str) {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            js_web_css(css.as_ptr(), css.len());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = css;
        }
    }

    fn web_route(&self) -> String {
        #[cfg(target_arch = "wasm32")]
        {
            let mut buffer = [0u8; 1024];
            let len = unsafe { js_web_route(buffer.as_mut_ptr(), buffer.len()) };
            if len > buffer.len() {
                return String::new();
            }
            String::from_utf8_lossy(&buffer[..len]).into_owned()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            String::new()
        }
    }

    fn web_storage_get(&self, key: &str) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        {
            let bytes = read_with_capacity(|buffer| unsafe {
                js_web_storage_get(key.as_ptr(), key.len(), buffer.as_mut_ptr(), buffer.len())
            })?;
            String::from_utf8(bytes).ok()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = key;
            None
        }
    }

    fn web_storage_set(&mut self, key: &str, value: &str) {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            js_web_storage_set(key.as_ptr(), key.len(), value.as_ptr(), value.len());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (key, value);
        }
    }

    fn web_fetch(&mut self, url: &str, on_success: &str, on_error: &str) {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            js_web_fetch(
                url.as_ptr(),
                url.len(),
                on_success.as_ptr(),
                on_success.len(),
                on_error.as_ptr(),
                on_error.len(),
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (url, on_success, on_error);
        }
    }

    fn web_request(&mut self, request: WebRequest<'_>) {
        let WebRequest {
            method,
            url,
            headers,
            body,
            timeout_ms,
            on_success,
            on_error,
        } = request;
        #[cfg(target_arch = "wasm32")]
        unsafe {
            js_web_request(
                method.as_ptr(),
                method.len(),
                url.as_ptr(),
                url.len(),
                headers.as_ptr(),
                headers.len(),
                body.as_ptr(),
                body.len(),
                timeout_ms,
                on_success.as_ptr(),
                on_success.len(),
                on_error.as_ptr(),
                on_error.len(),
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (method, url, headers, body, timeout_ms, on_success, on_error);
        }
    }
}

static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static INPUT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static CANVAS: Mutex<Option<Canvas>> = Mutex::new(None);

struct RunOutput {
    text: String,
    canvas: Option<Canvas>,
    failed: bool,
}

#[cfg(test)]
fn run_bytes(bytes: &[u8]) -> String {
    run_bytes_with_status(bytes).0
}

fn run_bytes_with_status(bytes: &[u8]) -> (String, bool) {
    let input = std::mem::take(&mut *INPUT.lock().expect("input lock"));
    let outcome = run_bytes_full(bytes, input);
    *CANVAS.lock().expect("canvas lock") = outcome.canvas;
    (outcome.text, outcome.failed)
}

#[cfg(test)]
fn run_bytes_with_input(bytes: &[u8], input: VecDeque<String>) -> String {
    run_bytes_full(bytes, input).text
}

fn run_bytes_full(bytes: &[u8], input: VecDeque<String>) -> RunOutput {
    let module = match cortex_bytecode::deserialize(bytes) {
        Ok(module) => module,
        Err(diagnostics) => {
            return RunOutput {
                text: diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.message_en.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                canvas: None,
                failed: true,
            };
        }
    };
    if let Err(diagnostics) = cortex_bytecode::verify(&module) {
        return RunOutput {
            text: diagnostics
                .iter()
                .map(|diagnostic| diagnostic.message_en.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            canvas: None,
            failed: true,
        };
    }
    let host = CaptureHost {
        out: Rc::new(RefCell::new(String::new())),
        input: Rc::new(RefCell::new(input)),
    };
    let output = host.out.clone();
    let mut vm = cortex_runtime::new_vm(module, Box::new(host));
    let (text, failed) = match vm.run() {
        Ok(_) => (output.borrow().clone(), false),
        Err(error) => {
            let mut text = output.borrow().clone();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&format_error(&error));
            (text, true)
        }
    };
    let canvas = vm.canvas();
    SESSION.with(|cell| {
        *cell.borrow_mut() = Some((vm, output));
    });
    RunOutput {
        text,
        canvas,
        failed,
    }
}

fn format_error(error: &RuntimeError) -> String {
    format!("{}: {} (line {})", error.code, error.message_en, error.line)
}

#[unsafe(no_mangle)]
pub extern "C" fn cortex_alloc(len: usize) -> *mut u8 {
    let mut bytes = Vec::<u8>::with_capacity(len);
    let pointer = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    pointer
}

/// Releases a buffer returned by [`cortex_alloc`].
///
/// # Safety
///
/// `pointer` and `len` must come from the same `cortex_alloc` call, and the
/// buffer must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cortex_dealloc(pointer: *mut u8, len: usize) {
    if !pointer.is_null() {
        unsafe {
            drop(Vec::from_raw_parts(pointer, len, len));
        }
    }
}

/// Queues one line of input for the next [`cortex_run`] call.
///
/// # Safety
///
/// `pointer` must point to at least `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cortex_push_input(pointer: *const u8, len: usize) -> i32 {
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
pub unsafe extern "C" fn cortex_run(pointer: *const u8, len: usize) -> i32 {
    if pointer.is_null() {
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    let (text, failed) = run_bytes_with_status(bytes);
    *OUTPUT.lock().expect("output lock") = text.into_bytes();
    if failed { 1 } else { 0 }
}

/// Compiles and runs Cortex source from a caller-owned UTF-8 buffer.
///
/// This is the browser playground entry point. It keeps the compiler in the
/// WASM module so a static page can run arbitrary user source without a server.
///
/// # Safety
///
/// `pointer` must point to at least `len` readable bytes for the duration of
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cortex_run_source(pointer: *const u8, len: usize) -> i32 {
    if pointer.is_null() {
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    let Ok(source) = std::str::from_utf8(bytes) else {
        *OUTPUT.lock().expect("output lock") = b"source is not valid UTF-8".to_vec();
        return 1;
    };
    let module = match cortex_runtime::compile_source(source, "playground.cortex") {
        Ok(module) => module,
        Err(diagnostics) => {
            let text = diagnostics
                .iter()
                .map(|diagnostic| {
                    format!(
                        "{}: {} / {} (line {})",
                        diagnostic.code,
                        diagnostic.message_en,
                        diagnostic.message_ar,
                        diagnostic.line.unwrap_or(0)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            *OUTPUT.lock().expect("output lock") = text.into_bytes();
            return 1;
        }
    };
    let (text, failed) = run_bytes_with_status(&cortex_bytecode::serialize(&module));
    *OUTPUT.lock().expect("output lock") = text.into_bytes();
    if failed { 1 } else { 0 }
}

/// Dispatches a DOM event to a top-level Cortex function.
///
/// # Safety
///
/// Both pointers must point to at least their stated lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cortex_dispatch(
    handler_pointer: *const u8,
    handler_len: usize,
    payload_pointer: *const u8,
    payload_len: usize,
) -> i32 {
    if handler_pointer.is_null() {
        return 1;
    }
    let handler_bytes = unsafe { std::slice::from_raw_parts(handler_pointer, handler_len) };
    let Ok(handler) = std::str::from_utf8(handler_bytes) else {
        return 1;
    };
    let payload = if payload_pointer.is_null() || payload_len == 0 {
        String::new()
    } else {
        let bytes = unsafe { std::slice::from_raw_parts(payload_pointer, payload_len) };
        String::from_utf8_lossy(bytes).into_owned()
    };
    SESSION.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((vm, output)) = guard.as_mut() else {
            return 1;
        };
        let value = vm.alloc_string(payload);
        let status = match vm.call_named(handler, &[value]) {
            Ok(_) => 0,
            Err(error) => {
                let mut text = output.borrow().clone();
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&format_error(&error));
                *output.borrow_mut() = text;
                1
            }
        };
        *OUTPUT.lock().expect("output lock") = output.borrow().clone().into_bytes();
        *CANVAS.lock().expect("canvas lock") = vm.canvas();
        status
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn cortex_output_ptr() -> *const u8 {
    OUTPUT.lock().expect("output lock").as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn cortex_output_len() -> usize {
    OUTPUT.lock().expect("output lock").len()
}

#[unsafe(no_mangle)]
pub extern "C" fn cortex_canvas_ptr() -> *const u8 {
    CANVAS
        .lock()
        .expect("canvas lock")
        .as_ref()
        .map(|canvas| canvas.pixels.as_ptr())
        .unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn cortex_canvas_len() -> usize {
    CANVAS
        .lock()
        .expect("canvas lock")
        .as_ref()
        .map(|canvas| canvas.pixels.len())
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn cortex_canvas_width() -> u32 {
    CANVAS
        .lock()
        .expect("canvas lock")
        .as_ref()
        .map(|canvas| canvas.width)
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn cortex_canvas_height() -> u32 {
    CANVAS
        .lock()
        .expect("canvas lock")
        .as_ref()
        .map(|canvas| canvas.height)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{
        OUTPUT, cortex_dispatch, run_bytes, run_bytes_full, run_bytes_with_input,
        run_bytes_with_status,
    };
    use std::collections::VecDeque;
    use std::sync::Mutex;

    // The run helpers share the SESSION/OUTPUT/CANVAS globals, so these tests
    // must not interleave.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn runs_serialized_bytecode_and_captures_output() {
        let _guard = TEST_LOCK.lock().unwrap();
        let module =
            cortex_runtime::compile_source("show \"hello\"\nshow str(2 + 3)\n", "test.cortex")
                .expect("compile");
        let bytes = cortex_bytecode::serialize(&module);
        assert_eq!(run_bytes(&bytes), "hello\n5\n");
    }

    #[test]
    fn reads_queued_input() {
        let _guard = TEST_LOCK.lock().unwrap();
        let module =
            cortex_runtime::compile_source("name = read_line()\nshow name\n", "test.cortex")
                .expect("compile");
        let bytes = cortex_bytecode::serialize(&module);
        let input = VecDeque::from(["Ali".to_string()]);
        assert_eq!(run_bytes_with_input(&bytes, input), "Ali\n");
    }

    #[test]
    fn file_io_is_unavailable_on_the_web() {
        let _guard = TEST_LOCK.lock().unwrap();
        let module = cortex_runtime::compile_source("read_file(\"x.txt\")\n", "test.cortex")
            .expect("compile");
        let bytes = cortex_bytecode::serialize(&module);
        let text = run_bytes_with_input(&bytes, VecDeque::new());
        assert!(text.contains("file I/O is not available"));
    }

    #[test]
    fn exposes_the_canvas_framebuffer() {
        let _guard = TEST_LOCK.lock().unwrap();
        let module = cortex_runtime::compile_source(
            "canvas_new(2, 2)\ncanvas_clear(0, 0, 0, 255)\ncanvas_pixel(1, 1, 255, 0, 0, 255)\n",
            "test.cortex",
        )
        .expect("compile");
        let bytes = cortex_bytecode::serialize(&module);
        let outcome = run_bytes_full(&bytes, VecDeque::new());
        assert_eq!(outcome.text, "");
        assert!(!outcome.failed);
        let canvas = outcome.canvas.expect("canvas");
        assert_eq!((canvas.width, canvas.height), (2, 2));
        assert_eq!(canvas.get(0, 0), Some([0, 0, 0, 255]));
        assert_eq!(canvas.get(1, 1), Some([255, 0, 0, 255]));
    }

    #[test]
    fn dispatches_dom_events_to_named_functions() {
        let _guard = TEST_LOCK.lock().unwrap();
        let module =
            cortex_runtime::compile_source("func handler text { show text }\n", "test.cortex")
                .expect("compile");
        let bytes = cortex_bytecode::serialize(&module);
        let text = run_bytes_with_input(&bytes, VecDeque::new());
        assert_eq!(text, "");
        let status = unsafe { cortex_dispatch(b"handler".as_ptr(), 7, b"hello".as_ptr(), 5) };
        assert_eq!(status, 0);
        let output = String::from_utf8(OUTPUT.lock().unwrap().clone()).unwrap();
        assert_eq!(output, "hello\n");
    }

    #[test]
    fn run_status_reports_runtime_failures() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ok = cortex_runtime::compile_source("show \"hi\"\n", "test.cortex").expect("compile");
        assert_eq!(
            run_bytes_with_status(&cortex_bytecode::serialize(&ok)),
            ("hi\n".to_string(), false)
        );
        let bad = cortex_runtime::compile_source("read_file(\"x.txt\")\n", "test.cortex")
            .expect("compile");
        let (text, failed) = run_bytes_with_status(&cortex_bytecode::serialize(&bad));
        assert!(failed);
        assert!(text.contains("file I/O is not available"));
    }

    #[test]
    fn reports_invalid_bytecode() {
        let _guard = TEST_LOCK.lock().unwrap();
        assert!(!run_bytes(&[0, 1, 2]).is_empty());
    }
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn read_with_capacity<F>(mut fetch: F) -> Option<Vec<u8>>
where
    F: FnMut(&mut [u8]) -> i32,
{
    const MAX: usize = 1 << 20;
    let mut capacity = 4096;
    loop {
        let mut buffer = vec![0u8; capacity];
        let length = fetch(&mut buffer);
        if length < 0 {
            return None;
        }
        let length = length as usize;
        if length <= buffer.len() {
            buffer.truncate(length);
            return Some(buffer);
        }
        if length > MAX {
            return None;
        }
        capacity = length;
    }
}

#[cfg(test)]
mod storage_tests {
    use super::read_with_capacity;

    #[test]
    fn grows_to_the_required_size() {
        let value = vec![b'x'; 64 * 1024];
        let mut calls = 0;
        let bytes = read_with_capacity(|buffer| {
            calls += 1;
            if buffer.len() < value.len() {
                return value.len() as i32;
            }
            buffer.copy_from_slice(&value);
            value.len() as i32
        })
        .expect("64 KiB value");
        assert_eq!(bytes.len(), 64 * 1024);
        assert_eq!(calls, 2);
    }

    #[test]
    fn missing_keys_return_none() {
        assert!(read_with_capacity(|_| -1).is_none());
    }

    #[test]
    fn refuses_oversized_values() {
        assert!(read_with_capacity(|_| (1 << 20) + 1).is_none());
    }
}
