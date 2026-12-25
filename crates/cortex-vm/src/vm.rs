use std::collections::{HashMap, HashSet, VecDeque, hash_map::RandomState};
use std::hash::{BuildHasher, Hash, Hasher};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use cortex_bytecode::{Constant, Module, Op};

use crate::Canvas;
use crate::error::RuntimeError;
use crate::frame::Frame;
use crate::heap::Heap;
use crate::tensor::Tensor;
use crate::value::{
    BoundMethodValue, ClassValue, ClosureValue, DictValue, FunctionValue, FutureState, FutureValue,
    FxHasher, InstanceValue, ObjId, Object, UnboundMethodValue, Value,
};
use cortex_graphics::Graphics;

/// Metadata returned by `stat`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStat {
    pub kind: String,
    pub size: u64,
    pub mtime: u64,
}

fn modified(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

const MAX_HOST_READ_BYTES: u64 = 64 * 1024 * 1024;

fn read_regular_file(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.file_type().is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    if metadata.len() > MAX_HOST_READ_BYTES {
        return Err("file exceeds the 64 MiB limit".to_string());
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_HOST_READ_BYTES {
        return Err("file exceeds the 64 MiB limit".to_string());
    }
    Ok(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadLineError {
    TimedOut,
}

pub trait Host {
    fn write(&mut self, text: &str);
    fn read_line(&mut self, prompt: &str) -> Option<String>;

    /// Reads a line, waiting at most `timeout` when one is supplied. The
    /// default keeps the blocking behavior for hosts that cannot poll.
    fn read_line_timeout(
        &mut self,
        prompt: &str,
        timeout: Option<std::time::Duration>,
    ) -> Result<Option<String>, ReadLineError> {
        let _ = timeout;
        Ok(self.read_line(prompt))
    }

    fn read_file(&mut self, path: &str) -> Result<String, String> {
        let path = match crate::sandbox::root() {
            Some(root) => crate::sandbox::resolve_read(&root, path)?,
            None => PathBuf::from(path),
        };
        String::from_utf8(read_regular_file(&path)?).map_err(|error| error.to_string())
    }

    fn read_bytes(&mut self, path: &str) -> Result<Vec<u8>, String> {
        let path = match crate::sandbox::root() {
            Some(root) => crate::sandbox::resolve_read(&root, path)?,
            None => PathBuf::from(path),
        };
        read_regular_file(&path)
    }

    fn write_bytes(&mut self, path: &str, contents: &[u8]) -> Result<(), String> {
        match crate::sandbox::root() {
            Some(root) => {
                let resolved = crate::sandbox::resolve_write(&root, path)?;
                std::fs::write(resolved, contents).map_err(|error| error.to_string())
            }
            None => std::fs::write(path, contents).map_err(|error| error.to_string()),
        }
    }

    fn write_file(&mut self, path: &str, contents: &str) -> Result<(), String> {
        match crate::sandbox::root() {
            Some(root) => {
                let resolved = crate::sandbox::resolve_write(&root, path)?;
                std::fs::write(resolved, contents).map_err(|error| error.to_string())
            }
            None => std::fs::write(path, contents).map_err(|error| error.to_string()),
        }
    }

    fn append_file(&mut self, path: &str, contents: &str) -> Result<(), String> {
        let target = match crate::sandbox::root() {
            Some(root) => crate::sandbox::resolve_write(&root, path)?,
            None => PathBuf::from(path),
        };
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(target)
            .map_err(|error| error.to_string())?;
        file.write_all(contents.as_bytes())
            .map_err(|error| error.to_string())
    }

    fn file_exists(&self, path: &str) -> bool {
        match crate::sandbox::root() {
            Some(root) => crate::sandbox::exists(&root, path),
            None => std::path::Path::new(path).exists(),
        }
    }

    fn make_dir(&mut self, path: &str) -> Result<(), String> {
        let target = match crate::sandbox::root() {
            Some(root) => crate::sandbox::resolve_write(&root, path)?,
            None => PathBuf::from(path),
        };
        std::fs::create_dir(target).map_err(|error| error.to_string())
    }

    fn make_dir_all(&mut self, path: &str) -> Result<(), String> {
        let target = match crate::sandbox::root() {
            Some(root) => crate::sandbox::resolve_write(&root, path)?,
            None => PathBuf::from(path),
        };
        std::fs::create_dir_all(target).map_err(|error| error.to_string())
    }

    fn remove_file(&mut self, path: &str) -> Result<(), String> {
        let target = match crate::sandbox::root() {
            Some(root) => crate::sandbox::resolve_write(&root, path)?,
            None => PathBuf::from(path),
        };
        std::fs::remove_file(target).map_err(|error| error.to_string())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let (source, target) = match crate::sandbox::root() {
            Some(root) => (
                crate::sandbox::resolve_write(&root, from)?,
                crate::sandbox::resolve_write(&root, to)?,
            ),
            None => (PathBuf::from(from), PathBuf::from(to)),
        };
        std::fs::rename(source, target).map_err(|error| error.to_string())
    }

    fn copy_file(&mut self, from: &str, to: &str) -> Result<(), String> {
        let (source, target) = match crate::sandbox::root() {
            Some(root) => (
                crate::sandbox::resolve_read(&root, from)?,
                crate::sandbox::resolve_write(&root, to)?,
            ),
            None => (PathBuf::from(from), PathBuf::from(to)),
        };
        std::fs::copy(source, target)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    /// Directory entry names, sorted, including dotfiles but not `.`/`..`.
    fn read_dir(&mut self, path: &str) -> Result<Vec<String>, String> {
        let directory = match crate::sandbox::root() {
            Some(root) => crate::sandbox::resolve_read(&root, path)?,
            None => PathBuf::from(path),
        };
        let entries = std::fs::read_dir(&directory)
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }

    /// `lstat`-style metadata: a symlink reports `kind = "symlink"`, while the
    /// sandbox still refuses links that escape the root.
    fn stat(&self, path: &str) -> Result<FileStat, String> {
        let (candidate, resolved) = match crate::sandbox::root() {
            Some(root) => {
                let canonical = crate::sandbox::resolve_read(&root, path)?;
                let candidate = if Path::new(path).is_absolute() {
                    PathBuf::from(path)
                } else {
                    root.join(path)
                };
                (candidate, Some(canonical))
            }
            None => (PathBuf::from(path), None),
        };
        let link = std::fs::symlink_metadata(&candidate)
            .map_err(|error| format!("cannot stat {path}: {error}"))?;
        if link.file_type().is_symlink() {
            if let Some(root) = crate::sandbox::root() {
                let canonical = std::fs::canonicalize(&candidate)
                    .map_err(|error| format!("cannot resolve {path}: {error}"))?;
                let root = std::fs::canonicalize(&root)
                    .map_err(|error| format!("sandbox root: {error}"))?;
                if !canonical.starts_with(&root) {
                    return Err(format!("path escapes the project sandbox: {path}"));
                }
            }
            return Ok(FileStat {
                kind: "symlink".into(),
                size: link.len(),
                mtime: modified(&link),
            });
        }
        let metadata = match resolved {
            Some(resolved) => std::fs::metadata(resolved),
            None => std::fs::metadata(&candidate),
        }
        .map_err(|error| format!("cannot stat {path}: {error}"))?;
        let kind = if metadata.is_dir() {
            "dir"
        } else if metadata.is_file() {
            "file"
        } else {
            "other"
        };
        Ok(FileStat {
            kind: kind.into(),
            size: metadata.len(),
            mtime: modified(&metadata),
        })
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn args(&self) -> Vec<String> {
        Vec::new()
    }

    /// Invocation name (argv[0]) when the host exposes one.
    fn process_name(&self) -> Option<String> {
        None
    }

    /// Exit status requested by the program via `exit(code)`.
    fn exit_code(&self) -> Option<i32> {
        None
    }

    fn set_exit_code(&mut self, _code: i32) {}

    /// Fills `bytes` from the host's cryptographically secure generator.
    ///
    /// Hosts without a CSPRNG must return an error; predictable fallbacks are
    /// not acceptable for tokens, nonces and UUIDs.
    fn random_bytes(&mut self, _bytes: &mut [u8]) -> Result<(), String> {
        Err("secure randomness is not available on this host".to_string())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn sleep_ms(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }

    #[cfg(target_arch = "wasm32")]
    fn sleep_ms(&mut self, _ms: u64) {}

    /// Presents a frame; returns whether the window is still open.
    fn present(&mut self, _pixels: &[u8], _width: u32, _height: u32) -> bool {
        true
    }

    fn window_open(&self) -> bool {
        false
    }

    fn key_down(&self, _key: &str) -> bool {
        false
    }

    fn key_pressed(&self, _key: &str) -> bool {
        false
    }

    fn mouse_x(&self) -> f32 {
        0.0
    }

    fn mouse_y(&self) -> f32 {
        0.0
    }

    fn mouse_down(&self, _button: u8) -> bool {
        false
    }

    fn mouse_wheel(&self) -> f32 {
        0.0
    }

    /// Whether this host can execute the `web_*` builtins. Only the browser
    /// runtime returns true; the native CLI reports a clear error instead of
    /// silently dropping the effect.
    fn supports_web(&self) -> bool {
        false
    }

    /// Replaces the web page's application HTML (browser host only).
    fn web_render(&mut self, _html: &str) {}

    fn web_title(&mut self, _title: &str) {}

    fn web_css(&mut self, _css: &str) {}

    fn web_route(&self) -> String {
        String::new()
    }

    fn web_storage_get(&self, _key: &str) -> Option<String> {
        None
    }

    fn web_storage_set(&mut self, _key: &str, _value: &str) {}

    fn web_fetch(&mut self, _url: &str, _on_success: &str, _on_error: &str) {}

    fn web_request(&mut self, _request: WebRequest<'_>) {}
}

pub struct WebRequest<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub headers: &'a str,
    pub body: &'a str,
    pub timeout_ms: u32,
    pub on_success: &'a str,
    pub on_error: &'a str,
}

static INTERRUPT_FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();
static HAS_EXIT_HOOKS: AtomicBool = AtomicBool::new(false);

/// Installs the process-wide SIGINT flag used by the CLI. Only the first call
/// wins; later VMs share the same flag.
pub fn install_interrupt_flag(flag: Arc<AtomicBool>) -> bool {
    INTERRUPT_FLAG.set(flag).is_ok()
}

pub fn interrupt_requested() -> bool {
    INTERRUPT_FLAG
        .get()
        .is_some_and(|flag| flag.load(Ordering::Relaxed))
}

pub fn has_exit_hooks() -> bool {
    HAS_EXIT_HOOKS.load(Ordering::Relaxed)
}

pub type NativeFn = fn(&mut Vm, &[Value]) -> Result<Value, RuntimeError>;

#[derive(Clone, Copy)]
struct Native {
    min_arity: u8,
    max_arity: u8,
    params: Option<&'static [&'static str]>,
    function: NativeFn,
}

pub type DebugHook = Box<dyn FnMut(&mut Vm, u32, u32) -> bool>;

pub struct Vm {
    module: Module,
    host: Box<dyn Host>,
    heap: Heap,
    globals: Vec<Option<Value>>,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    natives: HashMap<&'static str, Native>,
    allocations: usize,
    gc_threshold: usize,
    handlers: Vec<Handler>,
    exception: Option<Value>,
    debug: Option<DebugHook>,
    tasks: Vec<Task>,
    run_queue: VecDeque<usize>,
    future_waiters: HashMap<ObjId, Vec<usize>>,
    future_owner: HashMap<ObjId, usize>,
    unobserved: HashMap<ObjId, Value>,
    active_future: Option<ObjId>,
    active_task: Option<usize>,
    active_cancelled: bool,
    max_heap_bytes: usize,
    graphics: Option<Graphics>,
    deadline: Option<Instant>,
    deadline_total: Option<Duration>,
    deadline_ticks: u32,
    deadline_hard: bool,
    max_call_depth: usize,
    exit_hooks: Vec<Value>,
    fake_now: Option<i64>,
    rng_state: u64,
}

const MAX_LIVE_OBJECTS: usize = 1_000_000;
const MAX_COLLECTION_ITEMS: usize = 1_000_000;
const MAX_CALL_DEPTH: usize = 1_000;
const MAX_TRACE_FRAMES: usize = 50;
static RNG_SEED_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy)]
struct Handler {
    frame_index: usize,
    catch_ip: u32,
    stack_len: usize,
}

enum Flow {
    Continue,
    Return(Value),
    Suspend(ObjId),
}

#[derive(Clone, Copy)]
enum Resume {
    Value(Value),
    Error(Value),
    Cancelled,
}

#[derive(Default)]
struct Task {
    frames: Vec<Frame>,
    stack: Vec<Value>,
    handlers: Vec<Handler>,
    exception: Option<Value>,
    future: Option<ObjId>,
    waiting_on: Option<ObjId>,
    resume: Option<Resume>,
    done: bool,
}

enum ActiveOutcome {
    MainDone(Value),
    TaskDone,
    TaskFailed,
    TaskCancelled,
    Suspended,
    Error(RuntimeError),
}

/// SplitMix64 finalizer: a bijection on `u64`, so distinct seeds keep distinct
/// states, and `mix_seed(0)` is nonzero, which xorshift64 needs.
fn mix_seed(value: u64) -> u64 {
    let mut state = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    state = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    state ^ (state >> 31)
}

impl Vm {
    /// Reseeds this VM's random stream. Two VMs seeded with the same value
    /// produce identical draws, independently of other VMs or threads.
    pub fn seed_rng(&mut self, value: u64) {
        self.rng_state = mix_seed(value);
    }

    /// Advances this VM's xorshift64 stream and returns the next value.
    pub fn next_random(&mut self) -> u64 {
        if self.rng_state == 0 {
            let counter = RNG_SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u64(counter);
            self.rng_state = hasher.finish() | 1;
        }
        let mut state = self.rng_state;
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        self.rng_state = state;
        state
    }

    pub fn new(module: Module, host: Box<dyn Host>) -> Self {
        let globals = vec![None; module.globals.len()];
        let mut vm = Self {
            module,
            host,
            heap: Heap::new(),
            globals,
            stack: Vec::new(),
            frames: Vec::new(),
            natives: HashMap::new(),
            allocations: 0,
            gc_threshold: 4096,
            handlers: Vec::new(),
            exception: None,
            debug: None,
            tasks: Vec::new(),
            run_queue: VecDeque::new(),
            future_waiters: HashMap::new(),
            future_owner: HashMap::new(),
            unobserved: HashMap::new(),
            active_future: None,
            active_task: None,
            active_cancelled: false,
            max_heap_bytes: 64 * 1024 * 1024,
            graphics: None,
            deadline: None,
            deadline_total: None,
            deadline_ticks: 0,
            deadline_hard: false,
            max_call_depth: MAX_CALL_DEPTH,
            exit_hooks: Vec::new(),
            fake_now: None,
            rng_state: 0,
        };
        let main = vm.module.main;
        let bindings: Vec<(usize, String)> = vm
            .module
            .functions
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != main)
            .map(|(index, proto)| (index, proto.name.clone()))
            .collect();
        for (index, name) in bindings {
            if let Some(global) = vm.module.globals.iter().position(|item| item == &name) {
                let value = Value::Obj(vm.heap.alloc(Object::Function(FunctionValue {
                    proto: index as u32,
                    is_async: false,
                })));
                vm.globals[global] = Some(value);
            }
        }
        vm.register_native("len", 1, native_len);
        vm
    }

    pub fn heap_get_mut(&mut self, id: ObjId) -> &mut Object {
        self.heap.get_mut(id)
    }

    pub fn heap_get(&self, id: ObjId) -> &Object {
        self.heap.get(id)
    }

    pub fn set_memory_limit(&mut self, bytes: usize) {
        self.max_heap_bytes = bytes;
    }

    /// Sets a wall-clock deadline checked while executing bytecode.
    pub fn set_deadline(&mut self, deadline: Option<Instant>) {
        self.set_deadline_kind(deadline, true);
    }

    /// A hard deadline comes from an explicit `--timeout` and also stops
    /// servers and windows; the default batch deadline can be cleared by a
    /// long-running program.
    pub fn set_deadline_kind(&mut self, deadline: Option<Instant>, hard: bool) {
        self.deadline = deadline;
        self.deadline_total =
            deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
        self.deadline_ticks = 0;
        self.deadline_hard = hard;
    }

    /// Long-running programs (`http_listen`, window loops) opt out of the
    /// default limit while keeping an explicit `--timeout` in force.
    pub fn clear_default_deadline(&mut self) {
        if !self.deadline_hard {
            self.deadline = None;
            self.deadline_total = None;
        }
    }

    /// Maximum number of active call frames before CTX312.
    pub fn max_call_depth(&self) -> usize {
        self.max_call_depth
    }

    pub fn set_max_call_depth(&mut self, depth: usize) {
        self.max_call_depth = depth.max(1);
    }

    pub fn deadline_expired(&self) -> bool {
        self.deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
    }

    /// Time left before the deadline; `None` when no deadline is set.
    pub fn deadline_remaining(&self) -> Option<std::time::Duration> {
        self.deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now()))
    }

    /// Builds the timeout diagnostic with the active limit and a fix hint.
    pub fn timeout_error(&self) -> RuntimeError {
        match self.deadline_total {
            Some(total) => {
                let seconds = total.as_secs_f64();
                self.error(
                    "CTX313",
                    format!(
                        "execution timed out after {seconds:.1} s; raise it with --timeout SECS or disable it with --no-timeout"
                    ),
                    format!(
                        "انتهت مهلة التنفيذ بعد {seconds:.1} ثانية؛ ارفعها باستخدام --timeout SECS أو عطّلها باستخدام --no-timeout"
                    ),
                )
            }
            None => self.error("CTX313", "execution timed out", "انتهت مهلة التنفيذ"),
        }
    }

    pub fn check_deadline_now(&self) -> Result<(), RuntimeError> {
        if self.deadline_expired() {
            return Err(self.timeout_error());
        }
        Ok(())
    }

    pub fn heap_bytes(&self) -> usize {
        self.heap.bytes()
    }

    pub fn set_debug_hook(&mut self, hook: DebugHook) {
        self.debug = Some(hook);
    }

    pub fn function_name(&self, function: u32) -> String {
        self.module
            .functions
            .get(function as usize)
            .map(|proto| proto.name.clone())
            .unwrap_or_else(|| "?".into())
    }

    pub fn globals_snapshot(&self) -> Vec<(String, String)> {
        self.globals_values_snapshot()
            .into_iter()
            .map(|(name, value)| (name, self.format_value(value, 0)))
            .collect()
    }

    pub fn globals_values_snapshot(&self) -> Vec<(String, Value)> {
        self.module
            .globals
            .iter()
            .zip(self.globals.iter())
            .filter_map(|(name, value)| value.map(|value| (name.clone(), value)))
            .collect()
    }

    pub fn locals_snapshot(&self) -> Vec<(usize, String)> {
        self.locals_values_snapshot()
            .into_iter()
            .map(|(index, value)| (index, self.format_value(value, 0)))
            .collect()
    }

    pub fn locals_values_snapshot(&self) -> Vec<(usize, Value)> {
        self.frames
            .last()
            .map(|frame| {
                frame
                    .locals
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(index, value)| (index, self.resolve_cell(value)))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn global_value(&self, name: &str) -> Option<Value> {
        let index = self.module.globals.iter().position(|item| item == name)?;
        self.globals.get(index).copied().flatten()
    }

    pub fn local_value(&self, index: usize) -> Option<Value> {
        self.frames
            .last()?
            .locals
            .get(index)
            .copied()
            .map(|value| self.resolve_cell(value))
    }

    pub fn set_global_value(&mut self, name: &str, value: Value) -> bool {
        let Some(index) = self.module.globals.iter().position(|item| item == name) else {
            return false;
        };
        let Some(slot) = self.globals.get_mut(index) else {
            return false;
        };
        *slot = Some(value);
        true
    }

    pub fn set_local_value(&mut self, index: usize, value: Value) -> bool {
        let Some(slot) = self
            .frames
            .last()
            .and_then(|frame| frame.locals.get(index).copied())
        else {
            return false;
        };
        if let Value::Obj(id) = slot
            && matches!(self.heap.get(id), Object::Cell(_))
        {
            self.heap.replace(id, Object::Cell(value));
            return true;
        }
        let Some(frame) = self.frames.last_mut() else {
            return false;
        };
        let Some(slot) = frame.locals.get_mut(index) else {
            return false;
        };
        *slot = value;
        true
    }

    pub fn frame_depth(&self) -> usize {
        self.frames.len()
    }

    pub fn stack_snapshot(&self) -> Vec<String> {
        self.stack
            .iter()
            .map(|value| self.format_value(*value, 0))
            .collect()
    }

    pub fn backtrace(&self) -> Vec<String> {
        self.frames
            .iter()
            .map(|frame| {
                format!(
                    "{} (instruction {})",
                    self.function_name(frame.function),
                    frame.ip
                )
            })
            .collect()
    }

    pub fn host(&mut self) -> &mut dyn Host {
        self.host.as_mut()
    }

    pub fn read_line(&mut self, prompt: &str) -> Option<String> {
        self.host.read_line(prompt)
    }

    pub fn alloc_string(&mut self, text: String) -> Value {
        Value::Obj(self.alloc(Object::Str(text)))
    }

    pub fn alloc_object_value(&mut self, object: Object) -> Value {
        Value::Obj(self.alloc(object))
    }

    pub fn value_to_string(&self, value: Value) -> String {
        self.format_value(value, 0)
    }

    fn resolve_cell(&self, value: Value) -> Value {
        if let Value::Obj(id) = value
            && let Object::Cell(inner) = self.heap.get(id)
        {
            return *inner;
        }
        value
    }

    pub fn is_callable(&self, value: Value) -> bool {
        match value {
            Value::Obj(id) => match self.heap.get(id) {
                Object::Function(_)
                | Object::Closure(_)
                | Object::BoundMethod(_)
                | Object::UnboundMethod(_)
                | Object::Class(_) => true,
                Object::Str(name) => self.natives.contains_key(name.as_str()),
                _ => false,
            },
            _ => false,
        }
    }

    pub fn type_name(&self, value: Value) -> &'static str {
        match value {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Obj(id) => match self.heap.get(id) {
                Object::Str(name) => {
                    if self.natives.contains_key(name.as_str()) {
                        "function"
                    } else {
                        "str"
                    }
                }
                Object::List(_) => "list",
                Object::Dict(_) => "dict",
                Object::Set(_) => "set",
                Object::Function(_) => "function",
                Object::Closure(_) => "function",
                Object::Cell(_) => "cell",
                Object::Class(_) => "class",
                Object::Instance(_) => "instance",
                Object::BoundMethod(_) => "function",
                Object::UnboundMethod(_) => "function",
                Object::Future(_) => "future",
                Object::Native(native) => native.kind(),
                Object::Decimal(_) => "decimal",
            },
        }
    }

    pub fn is_truthy(&self, value: Value) -> bool {
        self.truthy(value)
    }

    pub fn write_output(&mut self, text: &str) {
        self.host.write(text);
    }

    pub fn runtime_error(
        &self,
        code: &'static str,
        message_en: impl Into<String>,
        message_ar: impl Into<String>,
    ) -> RuntimeError {
        self.error(code, message_en, message_ar)
    }

    pub fn graphics(&self) -> Option<&Graphics> {
        self.graphics.as_ref()
    }

    pub fn graphics_mut(&mut self) -> Option<&mut Graphics> {
        self.graphics.as_mut()
    }

    /// Snapshot of the current surface as straight RGBA, for hosts.
    pub fn canvas(&self) -> Option<Canvas> {
        self.graphics.as_ref().map(|graphics| Canvas {
            width: graphics.width(),
            height: graphics.height(),
            pixels: graphics.pixels(),
        })
    }

    pub fn canvas_new(&mut self, width: u32, height: u32) {
        self.graphics = Graphics::new(width, height);
    }

    pub fn register_native(&mut self, name: &'static str, arity: u8, function: NativeFn) {
        self.insert_native(
            name,
            Native {
                min_arity: arity,
                max_arity: arity,
                params: None,
                function,
            },
        );
    }

    pub fn register_native_range(
        &mut self,
        name: &'static str,
        min_arity: u8,
        max_arity: u8,
        function: NativeFn,
    ) {
        self.insert_native(
            name,
            Native {
                min_arity,
                max_arity,
                params: None,
                function,
            },
        );
    }

    pub fn register_native_params(
        &mut self,
        name: &'static str,
        arity: u8,
        params: &'static [&'static str],
        function: NativeFn,
    ) {
        self.insert_native(
            name,
            Native {
                min_arity: arity,
                max_arity: arity,
                params: Some(params),
                function,
            },
        );
    }

    pub fn register_native_range_params(
        &mut self,
        name: &'static str,
        min_arity: u8,
        max_arity: u8,
        params: &'static [&'static str],
        function: NativeFn,
    ) {
        self.insert_native(
            name,
            Native {
                min_arity,
                max_arity,
                params: Some(params),
                function,
            },
        );
    }

    pub fn set_native_params(&mut self, name: &'static str, params: &'static [&'static str]) {
        if let Some(native) = self.natives.get_mut(name) {
            native.params = Some(params);
        }
    }

    fn insert_native(&mut self, name: &'static str, native: Native) {
        self.natives.insert(name, native);
        let value = Value::Obj(self.heap.alloc(Object::Str(name.to_string())));
        if let Some(index) = self.module.globals.iter().position(|global| global == name) {
            self.globals[index] = Some(value);
        } else {
            self.module.globals.push(name.to_string());
            self.globals.push(Some(value));
        }
    }

    pub fn module(&self) -> &Module {
        &self.module
    }

    /// Replaces the code while preserving globals by name and the live heap.
    /// REPL sessions use this to add snippets without rebuilding the VM.
    pub fn replace_module(&mut self, module: Module) {
        let old: std::collections::HashMap<&str, Value> = self
            .module
            .globals
            .iter()
            .zip(self.globals.iter())
            .filter_map(|(name, value)| value.map(|value| (name.as_str(), value)))
            .collect();
        let globals = module
            .globals
            .iter()
            .map(|name| old.get(name.as_str()).copied())
            .collect();
        self.module = module;
        self.globals = globals;
    }

    /// Clears execution state after a failed snippet while keeping globals and
    /// heap objects alive.
    pub fn reset_execution(&mut self) {
        self.frames.clear();
        self.stack.clear();
        self.handlers.clear();
        self.exception = None;
        self.tasks.clear();
        self.run_queue.clear();
        self.future_waiters.clear();
        self.future_owner.clear();
        self.unobserved.clear();
        self.active_future = None;
        self.active_task = None;
        self.active_cancelled = false;
    }

    /// Overrides `now_ms`/`now_s` for deterministic tests. `None` restores the
    /// system clock.
    pub fn set_fake_now(&mut self, millis: Option<i64>) {
        self.fake_now = millis;
    }

    pub fn fake_now(&self) -> Option<i64> {
        self.fake_now
    }

    /// Registers a callback to run once after the program finishes, whether it
    /// returns normally, throws, or is stopped by SIGINT.
    pub fn register_exit_hook(&mut self, callback: Value) {
        self.exit_hooks.push(callback);
        HAS_EXIT_HOOKS.store(true, Ordering::Relaxed);
    }

    /// Runs registered exit hooks in reverse registration order. Hook errors
    /// are reported to stderr; the first one is returned so the runtime can
    /// turn an otherwise successful run into a failure.
    pub fn run_exit_hooks(&mut self) -> Option<RuntimeError> {
        let hooks = std::mem::take(&mut self.exit_hooks);
        let mut first_error = None;
        for hook in hooks.into_iter().rev() {
            if let Err(error) = self.call_value(hook, Vec::new()) {
                eprintln!("at_exit: {error}");
                first_error.get_or_insert(error);
            }
        }
        first_error
    }

    pub fn run(&mut self) -> Result<Value, RuntimeError> {
        let main = self.module.main;
        let locals = match self.module.functions.get(main) {
            Some(proto) => proto.locals as usize,
            None => {
                return Err(self.error(
                    "CTX302",
                    "module has no main function",
                    "لا توجد دالة رئيسية",
                ));
            }
        };
        self.active_future = None;
        self.active_task = None;
        self.active_cancelled = false;
        self.frames.push(Frame {
            function: main as u32,
            ip: 0,
            base: 0,
            locals: vec![Value::Null; locals],
            constructor: false,
        });
        loop {
            match self.run_active() {
                ActiveOutcome::MainDone(value) => {
                    self.drain_tasks()?;
                    if let Some(payload) = self.unobserved.values().next().copied() {
                        return Err(self.throw_error(payload));
                    }
                    return Ok(value);
                }
                ActiveOutcome::Error(error) => return Err(error),
                ActiveOutcome::TaskDone
                | ActiveOutcome::TaskFailed
                | ActiveOutcome::TaskCancelled
                | ActiveOutcome::Suspended => {}
            }
            let Some(index) = self.next_task() else {
                if self.has_pending_tasks() {
                    return Err(self.error(
                        "CTX309",
                        "async deadlock: no runnable tasks",
                        "حالة توقف تام في المهام غير المتزامنة",
                    ));
                }
                return Err(self.error("CTX302", "no active task", "لا توجد مهمة نشطة"));
            };
            if let Some(ActiveOutcome::Error(error)) = self.resume_task(index)? {
                return Err(error);
            }
        }
    }

    /// Calls a top-level function by name after the program has run.
    ///
    /// The web host uses this to dispatch DOM events; the global state and the
    /// heap are preserved between calls.
    pub fn call_named(&mut self, name: &str, args: &[Value]) -> Result<Value, RuntimeError> {
        let index = self
            .module
            .functions
            .iter()
            .position(|function| function.name == name)
            .ok_or_else(|| {
                self.error(
                    "CTX003",
                    format!("unknown function `{name}`"),
                    "دالة غير معروفة",
                )
            })?;
        if !self.frames.is_empty() {
            return Err(self.error(
                "CTX302",
                "cannot dispatch an event while running",
                "لا يمكن إرسال حدث أثناء التنفيذ",
            ));
        }
        self.call_proto(index as u32, None, args.to_vec(), false, Vec::new())?;
        self.active_future = None;
        self.active_task = None;
        self.active_cancelled = false;
        loop {
            match self.run_active() {
                ActiveOutcome::MainDone(value) => {
                    self.drain_tasks()?;
                    if let Some(payload) = self.unobserved.values().next().copied() {
                        return Err(self.throw_error(payload));
                    }
                    return Ok(value);
                }
                ActiveOutcome::Error(error) => return Err(error),
                ActiveOutcome::TaskDone
                | ActiveOutcome::TaskFailed
                | ActiveOutcome::TaskCancelled
                | ActiveOutcome::Suspended => {}
            }
            let Some(index) = self.next_task() else {
                if self.has_pending_tasks() {
                    return Err(self.error(
                        "CTX309",
                        "async deadlock: no runnable tasks",
                        "حالة توقف تام في المهام غير المتزامنة",
                    ));
                }
                return Err(self.error("CTX302", "no active task", "لا توجد مهمة نشطة"));
            };
            if let Some(ActiveOutcome::Error(error)) = self.resume_task(index)? {
                return Err(error);
            }
        }
    }

    /// Calls a synchronous callable from native code and returns its result.
    ///
    /// The callback runs on top of the current frame stack, so native functions
    /// such as `sort_by` can invoke user comparators without leaving the VM.
    /// Async callables are rejected because a native callback cannot suspend the
    /// caller's active task.
    pub fn call_value(&mut self, callee: Value, args: Vec<Value>) -> Result<Value, RuntimeError> {
        if self.callable_is_async(callee) {
            return Err(self.error(
                "CTX302",
                "callback must be a synchronous function",
                "يجب أن يكون رد النداء دالة متزامنة",
            ));
        }
        let frame_depth = self.frames.len();
        let stack_depth = self.stack.len();
        let handler_depth = self.handlers.len();
        let saved_exception = self.exception.take();
        let result = (|| {
            self.invoke(callee, args)?;
            if self.frames.len() <= frame_depth {
                return self.pop();
            }
            self.run_callback(frame_depth)
        })();
        self.frames.truncate(frame_depth);
        self.stack.truncate(stack_depth);
        self.handlers.truncate(handler_depth);
        self.exception = saved_exception;
        result
    }

    fn callable_is_async(&self, callee: Value) -> bool {
        let Value::Obj(id) = callee else {
            return false;
        };
        match self.heap.get(id) {
            Object::Function(function) => function.is_async,
            Object::Closure(closure) => closure.is_async,
            Object::BoundMethod(bound) => match bound.method {
                Value::Obj(method) => match self.heap.get(method) {
                    Object::Function(function) => function.is_async,
                    _ => false,
                },
                _ => false,
            },
            Object::UnboundMethod(unbound) => match unbound.method {
                Value::Obj(method) => match self.heap.get(method) {
                    Object::Function(function) => function.is_async,
                    _ => false,
                },
                _ => false,
            },
            _ => false,
        }
    }

    fn run_callback(&mut self, stop_depth: usize) -> Result<Value, RuntimeError> {
        loop {
            if self.frames.len() <= stop_depth {
                return self.pop();
            }
            if self.deadline.is_some()
                && let Err(error) = self.check_deadline()
            {
                if let Some(error) = self.callback_failure(error, stop_depth) {
                    return Err(error);
                }
                continue;
            }
            if self.allocations >= self.gc_threshold || self.heap.bytes() > self.max_heap_bytes / 2
            {
                self.collect_gc();
            }
            if self.heap.live() >= MAX_LIVE_OBJECTS {
                let error = self.error(
                    "CTX314",
                    format!(
                        "heap object limit exceeded ({} live objects)",
                        MAX_LIVE_OBJECTS
                    ),
                    format!("تم تجاوز حد كائنات الذاكرة ({} كائن)", MAX_LIVE_OBJECTS),
                );
                if let Some(error) = self.callback_failure(error, stop_depth) {
                    return Err(error);
                }
                continue;
            }
            if self.heap.bytes() > self.max_heap_bytes {
                let error = self.error(
                    "CTX310",
                    format!(
                        "heap memory limit exceeded ({} bytes); raise it with --heap BYTES",
                        self.max_heap_bytes
                    ),
                    format!(
                        "تم تجاوز حد ذاكرة الكومة ({} بايت)؛ ارفع الحد باستخدام --heap BYTES",
                        self.max_heap_bytes
                    ),
                );
                if let Some(error) = self.callback_failure(error, stop_depth) {
                    return Err(error);
                }
                continue;
            }
            let frame_index = self.frames.len() - 1;
            let function = self.frames[frame_index].function;
            let ip = self.frames[frame_index].ip;
            let code_len = self.module.functions[function as usize].code.len();
            if ip >= code_len {
                return Err(self.error(
                    "CTX302",
                    "instruction pointer left the function",
                    "مؤشر التعليمات خارج الدالة",
                ));
            }
            let (line, _) = cortex_bytecode::module::unpack_location(
                self.module.functions[function as usize]
                    .lines
                    .get(ip)
                    .copied()
                    .unwrap_or(0),
            );
            if let Some(mut hook) = self.debug.take() {
                let keep_running = hook(self, function, line);
                self.debug = Some(hook);
                if !keep_running {
                    self.frames[frame_index].ip += 1;
                    return Err(self.error(
                        "CTX303",
                        "execution stopped by the debugger",
                        "تم إيقاف التنفيذ بواسطة المنقح",
                    ));
                }
            }
            let op = self.module.functions[function as usize].code[ip];
            self.frames[frame_index].ip += 1;
            match self.execute_op(op, function) {
                Ok(Flow::Continue) => {}
                Ok(Flow::Return(value)) => return Ok(value),
                Ok(Flow::Suspend(_)) => {
                    return Err(self.error(
                        "CTX302",
                        "callback cannot suspend the active task",
                        "لا يمكن لرد النداء تعليق المهمة النشطة",
                    ));
                }
                Err(error) => {
                    if let Some(error) = self.callback_failure(error, stop_depth) {
                        return Err(error);
                    }
                }
            }
        }
    }

    fn callback_failure(&mut self, error: RuntimeError, stop_depth: usize) -> Option<RuntimeError> {
        let handled = self
            .handlers
            .iter()
            .any(|handler| handler.frame_index >= stop_depth);
        if handled && self.handle_exception(&error) {
            None
        } else {
            Some(error)
        }
    }

    fn check_deadline(&mut self) -> Result<(), RuntimeError> {
        let Some(deadline) = self.deadline else {
            return Ok(());
        };
        self.deadline_ticks = self.deadline_ticks.wrapping_add(1);
        if self.deadline_ticks & 0x3ff == 0 && Instant::now() >= deadline {
            return Err(self.timeout_error());
        }
        Ok(())
    }

    fn run_active(&mut self) -> ActiveOutcome {
        loop {
            if self.deadline.is_some()
                && let Err(error) = self.check_deadline()
            {
                if self.handle_exception(&error) {
                    continue;
                }
                return self.fail_active(error);
            }
            if interrupt_requested() {
                self.host.set_exit_code(130);
                let error = self.error("CTX000", "130", "");
                if self.handle_exception(&error) {
                    continue;
                }
                return self.fail_active(error);
            }
            if self.active_cancelled {
                self.active_cancelled = false;
                return ActiveOutcome::TaskCancelled;
            }
            if self.allocations >= self.gc_threshold || self.heap.bytes() > self.max_heap_bytes / 2
            {
                self.collect_gc();
            }
            if self.heap.live() >= MAX_LIVE_OBJECTS {
                let error = self.error(
                    "CTX314",
                    format!(
                        "heap object limit exceeded ({} live objects)",
                        MAX_LIVE_OBJECTS
                    ),
                    format!("تم تجاوز حد كائنات الذاكرة ({} كائن)", MAX_LIVE_OBJECTS),
                );
                if self.handle_exception(&error) {
                    continue;
                }
                return self.fail_active(error);
            }
            if self.heap.bytes() > self.max_heap_bytes {
                let error = self.error(
                    "CTX310",
                    format!(
                        "heap memory limit exceeded ({} bytes); raise it with --heap BYTES",
                        self.max_heap_bytes
                    ),
                    format!(
                        "تم تجاوز حد ذاكرة الكومة ({} بايت)؛ ارفع الحد باستخدام --heap BYTES",
                        self.max_heap_bytes
                    ),
                );
                if self.handle_exception(&error) {
                    continue;
                }
                return self.fail_active(error);
            }
            let frame_index = self.frames.len() - 1;
            let function = self.frames[frame_index].function;
            let ip = self.frames[frame_index].ip;
            let code_len = self.module.functions[function as usize].code.len();
            if ip >= code_len {
                let error = self.error(
                    "CTX302",
                    "instruction pointer left the function",
                    "مؤشر التعليمات خارج الدالة",
                );
                if self.handle_exception(&error) {
                    continue;
                }
                return self.fail_active(error);
            }
            let (line, _) = cortex_bytecode::module::unpack_location(
                self.module.functions[function as usize]
                    .lines
                    .get(ip)
                    .copied()
                    .unwrap_or(0),
            );
            if let Some(mut hook) = self.debug.take() {
                let keep_running = hook(self, function, line);
                self.debug = Some(hook);
                if !keep_running {
                    self.frames[frame_index].ip += 1;
                    let error = self.error(
                        "CTX303",
                        "execution stopped by the debugger",
                        "تم إيقاف التنفيذ بواسطة المنقح",
                    );
                    if self.handle_exception(&error) {
                        continue;
                    }
                    return self.fail_active(error);
                }
            }
            let op = self.module.functions[function as usize].code[ip];
            self.frames[frame_index].ip += 1;
            match self.execute_op(op, function) {
                Ok(Flow::Continue) => {}
                Ok(Flow::Return(value)) => return self.finish_active(value),
                Ok(Flow::Suspend(future)) => {
                    self.suspend_active(future);
                    return ActiveOutcome::Suspended;
                }
                Err(error) => {
                    if self.handle_exception(&error) {
                        continue;
                    }
                    return self.fail_active(error);
                }
            }
        }
    }

    fn finish_active(&mut self, value: Value) -> ActiveOutcome {
        self.active_cancelled = false;
        if let Some(future) = self.active_future.take() {
            self.fulfill(future, value);
            ActiveOutcome::TaskDone
        } else {
            ActiveOutcome::MainDone(value)
        }
    }

    fn fail_active(&mut self, error: RuntimeError) -> ActiveOutcome {
        let payload = match error.payload {
            Some(value) => value,
            None => self.alloc_string(format!("{}: {}", error.code, error.message_en)),
        };
        self.active_cancelled = false;
        if let Some(future) = self.active_future.take() {
            self.reject(future, payload);
            ActiveOutcome::TaskFailed
        } else {
            ActiveOutcome::Error(error)
        }
    }

    fn reject_active(&mut self, payload: Value) -> ActiveOutcome {
        self.active_cancelled = false;
        if let Some(future) = self.active_future.take() {
            self.reject(future, payload);
            ActiveOutcome::TaskFailed
        } else {
            ActiveOutcome::Error(self.throw_error(payload))
        }
    }

    fn suspend_active(&mut self, future: ObjId) {
        let task = Task {
            frames: std::mem::take(&mut self.frames),
            stack: std::mem::take(&mut self.stack),
            handlers: std::mem::take(&mut self.handlers),
            exception: self.exception.take(),
            future: self.active_future.take(),
            waiting_on: Some(future),
            resume: None,
            done: false,
        };
        let index = if let Some(index) = self.active_task.take() {
            self.tasks[index] = task;
            index
        } else {
            self.tasks.push(task);
            self.tasks.len() - 1
        };
        self.future_waiters.entry(future).or_default().push(index);
    }

    fn resume_task(&mut self, index: usize) -> Result<Option<ActiveOutcome>, RuntimeError> {
        let task = std::mem::replace(
            &mut self.tasks[index],
            Task {
                done: true,
                ..Task::default()
            },
        );
        if task.done {
            return Ok(Some(ActiveOutcome::TaskDone));
        }
        self.frames = task.frames;
        self.stack = task.stack;
        self.handlers = task.handlers;
        self.exception = task.exception;
        self.active_future = task.future;
        self.active_task = Some(index);
        self.active_cancelled = false;
        match task.resume {
            None => Ok(None),
            Some(Resume::Value(value)) => {
                self.stack.push(value);
                Ok(None)
            }
            Some(Resume::Error(payload)) => {
                let error = self.throw_error(payload);
                if self.handle_exception(&error) {
                    Ok(None)
                } else {
                    Ok(Some(self.reject_active(payload)))
                }
            }
            Some(Resume::Cancelled) => {
                let payload = self.alloc_string("future was cancelled".into());
                let mut error = self.error("CTX308", "future was cancelled", "تم إلغاء المهمة");
                error.payload = Some(payload);
                if self.handle_exception(&error) {
                    Ok(None)
                } else {
                    Ok(Some(self.reject_active(payload)))
                }
            }
        }
    }

    fn fulfill(&mut self, id: ObjId, value: Value) {
        if let Object::Future(future) = self.heap.get_mut(id)
            && matches!(future.state, FutureState::Pending)
        {
            future.state = FutureState::Fulfilled(value);
        }
        self.unobserved.remove(&id);
        self.future_owner.remove(&id);
        self.wake(id, Resume::Value(value));
    }

    fn reject(&mut self, id: ObjId, payload: Value) {
        if let Object::Future(future) = self.heap.get_mut(id)
            && matches!(future.state, FutureState::Pending)
        {
            future.state = FutureState::Rejected(payload);
        }
        self.future_owner.remove(&id);
        let has_waiters = self
            .future_waiters
            .get(&id)
            .is_some_and(|waiters| !waiters.is_empty());
        if !has_waiters {
            self.unobserved.insert(id, payload);
        }
        self.wake(id, Resume::Error(payload));
    }

    fn wake(&mut self, id: ObjId, resume: Resume) {
        let Some(waiters) = self.future_waiters.remove(&id) else {
            return;
        };
        for index in waiters {
            let Some(task) = self.tasks.get_mut(index) else {
                continue;
            };
            if task.done {
                continue;
            }
            task.resume = Some(resume);
            task.waiting_on = None;
            self.run_queue.push_back(index);
        }
    }

    fn next_task(&mut self) -> Option<usize> {
        while let Some(index) = self.run_queue.pop_front() {
            if index < self.tasks.len() && !self.tasks[index].done {
                return Some(index);
            }
        }
        None
    }

    fn has_pending_tasks(&self) -> bool {
        self.tasks
            .iter()
            .any(|task| !task.done && (task.waiting_on.is_some() || task.resume.is_some()))
    }

    fn drain_tasks(&mut self) -> Result<(), RuntimeError> {
        loop {
            let Some(index) = self.next_task() else {
                if self.has_pending_tasks() {
                    return Err(self.error(
                        "CTX309",
                        "async deadlock: no runnable tasks",
                        "حالة توقف تام في المهام غير المتزامنة",
                    ));
                }
                return Ok(());
            };
            if let Some(outcome) = self.resume_task(index)? {
                if let ActiveOutcome::Error(error) = outcome {
                    return Err(error);
                }
                continue;
            }
            if let ActiveOutcome::Error(error) = self.run_active() {
                return Err(error);
            }
        }
    }

    fn spawn_task(
        &mut self,
        proto: u32,
        receiver: Option<Value>,
        args: Vec<Value>,
        captures: Vec<Value>,
    ) -> Result<(), RuntimeError> {
        self.spawn_task_kwargs(proto, receiver, args, captures, Vec::new())
    }

    fn spawn_task_kwargs(
        &mut self,
        proto: u32,
        receiver: Option<Value>,
        args: Vec<Value>,
        captures: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(), RuntimeError> {
        let (mut locals, capture_start) = self.bind_arguments(proto, receiver, args, kwargs)?;
        for (index, capture) in captures.into_iter().enumerate() {
            if let Some(slot) = locals.get_mut(capture_start + index) {
                *slot = capture;
            }
        }
        let future = self.alloc(Object::Future(FutureValue {
            state: FutureState::Pending,
        }));
        let task = Task {
            frames: vec![Frame {
                function: proto,
                ip: 0,
                base: 0,
                locals,
                constructor: false,
            }],
            stack: Vec::new(),
            handlers: Vec::new(),
            exception: None,
            future: Some(future),
            waiting_on: None,
            resume: None,
            done: false,
        };
        let index = self.tasks.len();
        self.tasks.push(task);
        self.future_owner.insert(future, index);
        self.run_queue.push_back(index);
        self.stack.push(Value::Obj(future));
        Ok(())
    }

    pub fn alloc_pending_future(&mut self) -> Value {
        Value::Obj(self.alloc(Object::Future(FutureValue {
            state: FutureState::Pending,
        })))
    }

    pub fn cancel_future(&mut self, id: ObjId) -> bool {
        let pending = matches!(
            self.heap.get(id),
            Object::Future(future) if matches!(future.state, FutureState::Pending)
        );
        if !pending {
            return false;
        }
        if let Object::Future(future) = self.heap.get_mut(id) {
            future.state = FutureState::Cancelled;
        }
        let mut cascade = None;
        if let Some(index) = self.future_owner.remove(&id) {
            if Some(index) == self.active_task {
                self.active_cancelled = true;
            } else if let Some(task) = self.tasks.get_mut(index) {
                task.done = true;
                if let Some(waiting) = task.waiting_on.take() {
                    if let Some(waiters) = self.future_waiters.get_mut(&waiting) {
                        waiters.retain(|waiter| *waiter != index);
                    }
                    cascade = Some(waiting);
                }
            }
        }
        self.wake(id, Resume::Cancelled);
        if let Some(waiting) = cascade {
            self.cancel_future(waiting);
        }
        true
    }

    fn execute_op(&mut self, op: Op, function: u32) -> Result<Flow, RuntimeError> {
        match op {
            Op::Const(index) => {
                let value = self.constant_value(function, index)?;
                self.stack.push(value);
            }
            Op::Null => self.stack.push(Value::Null),
            Op::True => self.stack.push(Value::Bool(true)),
            Op::False => self.stack.push(Value::Bool(false)),
            Op::GetLocal(index) => {
                let value = self
                    .frames
                    .last()
                    .and_then(|frame| frame.locals.get(index as usize).copied());
                let Some(value) = value else {
                    return Err(self.error(
                        "CTX302",
                        "local index out of range",
                        "فهرس متغير محلي غير صالح",
                    ));
                };
                self.stack.push(self.resolve_cell(value));
            }
            Op::GetCell(index) => {
                let value = self
                    .frames
                    .last()
                    .and_then(|frame| frame.locals.get(index as usize).copied());
                let Some(value) = value else {
                    return Err(self.error(
                        "CTX302",
                        "local index out of range",
                        "فهرس متغير محلي غير صالح",
                    ));
                };
                self.stack.push(value);
            }
            Op::SetLocal(index) => {
                let value = self.pop()?;
                let len = self.frames.last().map_or(0, |frame| frame.locals.len());
                if index as usize >= len {
                    return Err(self.error(
                        "CTX302",
                        "local index out of range",
                        "فهرس متغير محلي غير صالح",
                    ));
                }
                let slot = self
                    .frames
                    .last()
                    .and_then(|frame| frame.locals.get(index as usize).copied());
                let mut stored = false;
                if let Some(Value::Obj(id)) = slot
                    && matches!(self.heap.get(id), Object::Cell(_))
                {
                    self.heap.replace(id, Object::Cell(value));
                    stored = true;
                }
                if !stored {
                    let frame = self.frames.last_mut().expect("frame");
                    frame.locals[index as usize] = value;
                }
            }
            Op::MakeCell(index) => {
                let current = self
                    .frames
                    .last()
                    .and_then(|frame| frame.locals.get(index as usize).copied());
                let Some(current) = current else {
                    return Err(self.error(
                        "CTX302",
                        "local index out of range",
                        "فهرس متغير محلي غير صالح",
                    ));
                };
                let cell = self.alloc(Object::Cell(current));
                let frame = self.frames.last_mut().expect("frame");
                frame.locals[index as usize] = Value::Obj(cell);
            }
            Op::GetGlobal(index) => {
                let value = self.globals.get(index as usize).copied().flatten();
                let Some(value) = value else {
                    let name = self
                        .module
                        .globals
                        .get(index as usize)
                        .cloned()
                        .unwrap_or_else(|| format!("#{index}"));
                    return Err(self.error(
                        "CTX003",
                        format!("undefined name '{name}'"),
                        format!("اسم غير معرّف '{name}'"),
                    ));
                };
                self.stack.push(value);
            }
            Op::SetGlobal(index) => {
                let value = self.pop()?;
                let len = self.globals.len();
                if index as usize >= len {
                    return Err(self.error(
                        "CTX302",
                        "global index out of range",
                        "فهرس متغير عام غير صالح",
                    ));
                }
                self.globals[index as usize] = Some(value);
            }
            Op::Pop => {
                self.pop()?;
            }
            Op::Dup => {
                let value = self.stack.last().copied();
                let Some(value) = value else {
                    return Err(self.error("CTX302", "stack underflow", "نقص في المكدس"));
                };
                self.stack.push(value);
            }
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::FloorDiv
            | Op::Mod
            | Op::Pow
            | Op::MatMul
            | Op::Eq
            | Op::Ne
            | Op::Lt
            | Op::Le
            | Op::Gt
            | Op::Ge
            | Op::In
            | Op::NotIn
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::Shl
            | Op::Shr => self.binary(op)?,
            Op::Neg => {
                let value = self.pop()?;
                self.stack.push(self.neg(value)?);
            }
            Op::Not => {
                let value = self.pop()?;
                self.stack.push(Value::Bool(!self.truthy(value)));
            }
            Op::BitNot => {
                let value = self.pop()?;
                match value {
                    Value::Int(value) => self.stack.push(Value::Int(!value)),
                    _ => return Err(self.type_error("~ expects an integer")),
                }
            }
            Op::TryBegin(target) => {
                let frame_index = self.frames.len() - 1;
                self.handlers.push(Handler {
                    frame_index,
                    catch_ip: target,
                    stack_len: self.stack.len(),
                });
            }
            Op::TryEnd => {
                let frame_index = self.frames.len().saturating_sub(1);
                match self.handlers.last() {
                    Some(handler) if handler.frame_index == frame_index => {
                        self.handlers.pop();
                    }
                    _ => {
                        return Err(self.error(
                            "CTX204",
                            "TryEnd without a handler in the current frame",
                            "إنهاء try بدون معالج في الإطار الحالي",
                        ));
                    }
                }
            }
            Op::Throw => {
                let value = self.pop()?;
                return Err(self.throw_error(value));
            }
            Op::CatchValue => {
                let value = self.exception.take().unwrap_or(Value::Null);
                self.stack.push(value);
            }
            Op::Jump(target) => {
                self.frames.last_mut().expect("frame").ip = target as usize;
            }
            Op::JumpIfFalse(target) => {
                let value = self.pop()?;
                if !self.truthy(value) {
                    self.frames.last_mut().expect("frame").ip = target as usize;
                }
            }
            Op::JumpIfTrue(target) => {
                let value = self.pop()?;
                if self.truthy(value) {
                    self.frames.last_mut().expect("frame").ip = target as usize;
                }
            }
            Op::MakeFunction(index) | Op::MakeAsyncFunction(index) => {
                let value = Value::Obj(self.alloc(Object::Function(FunctionValue {
                    proto: index,
                    is_async: matches!(op, Op::MakeAsyncFunction(_)),
                })));
                self.stack.push(value);
            }
            Op::MakeClosure(index, count) | Op::MakeAsyncClosure(index, count) => {
                let count = count as usize;
                if self.stack.len() < count {
                    return Err(self.error(
                        "CTX302",
                        "not enough values for closure",
                        "قيم غير كافية لإنشاء إغلاق",
                    ));
                }
                let captures = self.stack.split_off(self.stack.len() - count);
                let value = Value::Obj(self.alloc(Object::Closure(ClosureValue {
                    proto: index,
                    is_async: matches!(op, Op::MakeAsyncClosure(_, _)),
                    captures,
                })));
                self.stack.push(value);
            }
            Op::Await => {
                let value = self.pop()?;
                let future = match value {
                    Value::Obj(id) if matches!(self.heap.get(id), Object::Future(_)) => Some(id),
                    _ => None,
                };
                let Some(id) = future else {
                    self.stack.push(value);
                    return Ok(Flow::Continue);
                };
                let state = match self.heap.get(id) {
                    Object::Future(future) => future.state,
                    _ => unreachable!(),
                };
                match state {
                    FutureState::Fulfilled(value) => self.stack.push(value),
                    FutureState::Rejected(payload) => {
                        self.unobserved.remove(&id);
                        return Err(self.throw_error(payload));
                    }
                    FutureState::Cancelled => {
                        return Err(self.error(
                            "CTX308",
                            "future was cancelled",
                            "تم إلغاء المهمة",
                        ));
                    }
                    FutureState::Pending => return Ok(Flow::Suspend(id)),
                }
            }
            Op::Iterate => {
                let value = self.pop()?;
                let values = self.iterate(value)?;
                self.stack.push(values);
            }
            Op::CheckInt => {
                if !matches!(self.stack.last(), Some(Value::Int(value)) if *value >= 0) {
                    return Err(self.type_error("repeat count must be a non-negative integer"));
                }
            }
            Op::MakeClass(name, count) => {
                let class_name = self.prop_name(function, name)?;
                let method_count = count as usize;
                let needed = 1 + method_count * 2;
                if self.stack.len() < needed {
                    return Err(self.error(
                        "CTX302",
                        "not enough values for class",
                        "قيم غير كافية لإنشاء الفئة",
                    ));
                }
                let mut methods = Vec::with_capacity(method_count);
                let values = self.stack.split_off(self.stack.len() - method_count * 2);
                let mut iter = values.into_iter();
                while let (Some(name_value), Some(method)) = (iter.next(), iter.next()) {
                    let Value::Obj(name_id) = name_value else {
                        return Err(self.type_error("method name must be a string"));
                    };
                    let name = match self.heap.get(name_id) {
                        Object::Str(name) => name.clone(),
                        _ => return Err(self.type_error("method name must be a string")),
                    };
                    methods.push((name, method));
                }
                let base = self.pop()?;
                let base = match base {
                    Value::Null => None,
                    Value::Obj(id) => match self.heap.get(id) {
                        Object::Class(_) => Some(id),
                        _ => return Err(self.type_error("base must be a class")),
                    },
                    _ => return Err(self.type_error("base must be a class")),
                };
                let value = Value::Obj(self.alloc(Object::Class(ClassValue {
                    name: class_name,
                    base,
                    methods,
                })));
                self.stack.push(value);
            }
            Op::Call(argc) => {
                let count = argc as usize;
                if self.stack.len() < count + 1 {
                    return Err(self.error(
                        "CTX302",
                        "not enough values for call",
                        "قيم غير كافية للاستدعاء",
                    ));
                }
                let args = self.stack.split_off(self.stack.len() - count);
                let callee = self.pop()?;
                self.invoke(callee, args)?;
            }
            Op::CallKw(names, positional) => {
                let names = self.prop_name(function, names)?;
                let keyword_count = if names.is_empty() {
                    0
                } else {
                    names.split(',').count()
                };
                let positional = positional as usize;
                let needed = positional + keyword_count + 1;
                if self.stack.len() < needed {
                    return Err(self.error(
                        "CTX302",
                        "not enough values for call",
                        "قيم غير كافية للاستدعاء",
                    ));
                }
                let values = self.stack.split_off(self.stack.len() - keyword_count);
                let args = self.stack.split_off(self.stack.len() - positional);
                let callee = self.pop()?;
                let kwargs = names.split(',').map(str::to_string).zip(values).collect();
                self.invoke_kwargs(callee, args, kwargs)?;
            }
            Op::CallMethod(name, argc) => {
                let count = argc as usize;
                if self.stack.len() < count + 1 {
                    return Err(self.error(
                        "CTX302",
                        "not enough values for method call",
                        "قيم غير كافية لاستدعاء الطريقة",
                    ));
                }
                let args = self.stack.split_off(self.stack.len() - count);
                let receiver = self.pop()?;
                let name = self.prop_name(function, name)?;
                self.call_method(receiver, &name, args)?;
            }
            Op::Return => {
                let value = self.pop()?;
                let frame_index = self.frames.len() - 1;
                self.handlers
                    .retain(|handler| handler.frame_index < frame_index);
                let frame = self.frames.pop().expect("frame");
                self.stack.truncate(frame.base);
                let result = if frame.constructor {
                    frame.locals.first().copied().unwrap_or(Value::Null)
                } else {
                    value
                };
                if self.frames.is_empty() {
                    return Ok(Flow::Return(result));
                }
                self.stack.push(result);
            }
            Op::MakeList(count) => {
                let count = count as usize;
                if self.stack.len() < count {
                    return Err(self.error("CTX302", "stack underflow", "نقص في المكدس"));
                }
                let items = self.stack.split_off(self.stack.len() - count);
                let value = Value::Obj(self.alloc(Object::List(items)));
                self.stack.push(value);
            }
            Op::MakeDict(count) => {
                let count = count as usize;
                if self.stack.len() < count * 2 {
                    return Err(self.error("CTX302", "stack underflow", "نقص في المكدس"));
                }
                let values = self.stack.split_off(self.stack.len() - count * 2);
                let mut entries = DictValue::new(Vec::with_capacity(count));
                let mut iter = values.into_iter();
                while let (Some(key), Some(value)) = (iter.next(), iter.next()) {
                    entries.insert(
                        key,
                        value,
                        |candidate| self.dict_key_hash(candidate),
                        |left, right| self.values_equal(left, right),
                    );
                }
                let value = Value::Obj(self.alloc(Object::Dict(entries)));
                self.stack.push(value);
            }
            Op::Index => {
                let index = self.pop()?;
                let object = self.pop()?;
                let value = self.index(object, index)?;
                self.stack.push(value);
            }
            Op::SetIndex => {
                let value = self.pop()?;
                let index = self.pop()?;
                let object = self.pop()?;
                self.set_index(object, index, value)?;
            }
            Op::UnpackCheck(expected) => {
                let value = self.pop()?;
                let found = match value {
                    Value::Obj(id) => match self.heap.get(id) {
                        Object::List(items) => Some(items.len()),
                        Object::Str(text) => Some(text.chars().count()),
                        _ => None,
                    },
                    _ => None,
                };
                let Some(found) = found else {
                    return Err(self.type_error("unpacking expects a list or string"));
                };
                if found != expected as usize {
                    return Err(self.error(
                        "CTX302",
                        format!("unpacking expected {expected} values, got {found}"),
                        format!("التفكيك يتوقع {expected} قيمة لكنه وجد {found}"),
                    ));
                }
                self.stack.push(value);
            }
            Op::GetProp(name) => {
                let object = self.pop()?;
                let name = self.prop_name(function, name)?;
                let value = self.get_prop(object, &name)?;
                self.stack.push(value);
            }
            Op::SetProp(name) => {
                let value = self.pop()?;
                let object = self.pop()?;
                let name = self.prop_name(function, name)?;
                self.set_prop(object, &name, value)?;
            }
            Op::Show => {
                let value = self.pop()?;
                let mut text = self.format_value(value, 0);
                text.push('\n');
                self.host.write(&text);
            }
            Op::Input => {
                let value = match self.host.read_line("") {
                    Some(line) => Value::Obj(self.alloc(Object::Str(line))),
                    None => Value::Null,
                };
                self.stack.push(value);
            }
        }
        Ok(Flow::Continue)
    }

    fn throw_error(&mut self, value: Value) -> RuntimeError {
        let (code, message) = self.error_parts(value);
        let mut error = self.error(code, message, "خطأ مُطلق من البرنامج");
        error.payload = Some(self.throw_payload(value, code, &error.message_en));
        error
    }

    /// Code and message a caught value reports, so `error_code`,
    /// `error_message` and `error_kind` describe the error actually raised.
    pub fn error_parts(&self, value: Value) -> (&'static str, String) {
        match self.thrown_parts(value) {
            Some(parts) => parts,
            None => ("CTX307", self.thrown_message(value)),
        }
    }

    /// Text `error_message` reports for a value that is not a coded error. A
    /// forged `CTX000:` prefix is dropped: that code is the exit sentinel.
    fn thrown_message(&self, value: Value) -> String {
        let Value::Obj(id) = value else {
            return self.value_to_string(value);
        };
        match self.heap_get(id) {
            Object::Str(text) => {
                if let Some((code, message)) = text.split_once(':')
                    && code.trim() == crate::error::EXIT_CODE
                {
                    return message.trim().to_string();
                }
            }
            Object::Dict(_) => {
                if let Some(message) = self.heap_text(id, "message") {
                    return message;
                }
            }
            _ => {}
        }
        self.value_to_string(value)
    }

    /// `error_data` keeps the thrown value, except that a forged exit code is
    /// replaced so `error_code` reports the error that was actually raised.
    fn throw_payload(&mut self, value: Value, code: &'static str, message: &str) -> Value {
        if !self.claims_exit_code(value) {
            return value;
        }
        self.alloc_string(format!("{code}: {message}"))
    }

    fn claims_exit_code(&self, value: Value) -> bool {
        let Value::Obj(id) = value else {
            return false;
        };
        match self.heap_get(id) {
            Object::Str(text) => text
                .split_once(':')
                .is_some_and(|(code, _)| code.trim() == crate::error::EXIT_CODE),
            Object::Dict(_) => self
                .heap_text(id, "code")
                .is_some_and(|code| code.trim() == crate::error::EXIT_CODE),
            _ => false,
        }
    }

    /// `throw e` on a caught error keeps its code, and `throw {"code": ...,
    /// "message": ...}` raises that code, so re-raising is not `CTX307`.
    fn thrown_parts(&self, value: Value) -> Option<(&'static str, String)> {
        let Value::Obj(id) = value else {
            return None;
        };
        match self.heap_get(id) {
            Object::Str(text) => {
                let (code, message) = text.split_once(':')?;
                Some((
                    crate::error::throw_code(code.trim())?,
                    message.trim().to_string(),
                ))
            }
            Object::Dict(_) => {
                let code = crate::error::throw_code(&self.heap_text(id, "code")?)?;
                let message = self
                    .heap_text(id, "message")
                    .unwrap_or_else(|| self.value_to_string(value));
                Some((code, message))
            }
            _ => None,
        }
    }

    /// Value of a string-keyed dict field, or `None` when absent.
    pub fn heap_field(&self, id: ObjId, field: &str) -> Option<Value> {
        let Object::Dict(entries) = self.heap_get(id) else {
            return None;
        };
        entries.iter().find_map(|(key, value)| {
            let Value::Obj(key) = key else {
                return None;
            };
            match self.heap_get(*key) {
                Object::Str(text) if text.as_str() == field => Some(*value),
                _ => None,
            }
        })
    }

    pub fn heap_text(&self, id: ObjId, field: &str) -> Option<String> {
        self.heap_field(id, field)
            .map(|value| self.value_to_string(value))
    }

    fn handle_exception(&mut self, error: &RuntimeError) -> bool {
        if error.code == crate::error::EXIT_CODE {
            return false;
        }
        let Some(index) = self
            .handlers
            .iter()
            .rposition(|handler| handler.frame_index < self.frames.len())
        else {
            return false;
        };
        let handler = self.handlers[index];
        let payload = match error.payload {
            Some(value) => value,
            None => {
                let text = format!("{}: {}", error.code, error.message_en);
                self.alloc_string(text)
            }
        };
        while self.frames.len() > handler.frame_index + 1 {
            let frame = self.frames.pop().expect("frame");
            self.stack.truncate(frame.base);
        }
        self.stack.truncate(handler.stack_len);
        self.frames[handler.frame_index].ip = handler.catch_ip as usize;
        self.exception = Some(payload);
        self.handlers.truncate(index);
        true
    }

    fn invoke(&mut self, callee: Value, args: Vec<Value>) -> Result<(), RuntimeError> {
        match callee {
            Value::Obj(id) => match self.heap.get(id).clone() {
                Object::Function(function) => {
                    if function.is_async {
                        self.spawn_task(function.proto, None, args, Vec::new())
                    } else {
                        self.call_proto(function.proto, None, args, false, Vec::new())
                    }
                }
                Object::Closure(closure) => {
                    if closure.is_async {
                        self.spawn_task(closure.proto, None, args, closure.captures)
                    } else {
                        self.call_proto(closure.proto, None, args, false, closure.captures)
                    }
                }
                Object::Str(name) => self.invoke_native(&name, args),
                Object::Class(_) => self.construct(id, args),
                Object::BoundMethod(bound) => self.invoke_bound(bound, args),
                Object::UnboundMethod(unbound) => self.invoke_unbound(unbound, args),
                _ => Err(self.error(
                    "CTX302",
                    "value is not callable",
                    "القيمة غير قابلة للاستدعاء",
                )),
            },
            _ => Err(self.error(
                "CTX302",
                "value is not callable",
                "القيمة غير قابلة للاستدعاء",
            )),
        }
    }

    fn invoke_kwargs(
        &mut self,
        callee: Value,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(), RuntimeError> {
        match callee {
            Value::Obj(id) => match self.heap.get(id).clone() {
                Object::Function(function) => {
                    if function.is_async {
                        self.spawn_task_kwargs(function.proto, None, args, Vec::new(), kwargs)
                    } else {
                        self.call_proto_kwargs(
                            function.proto,
                            None,
                            args,
                            false,
                            Vec::new(),
                            kwargs,
                        )
                    }
                }
                Object::Closure(closure) => {
                    if closure.is_async {
                        self.spawn_task_kwargs(closure.proto, None, args, closure.captures, kwargs)
                    } else {
                        self.call_proto_kwargs(
                            closure.proto,
                            None,
                            args,
                            false,
                            closure.captures,
                            kwargs,
                        )
                    }
                }
                Object::Str(name) => self.invoke_native_kwargs(&name, args, kwargs),
                Object::Class(_) => self.construct_kwargs(id, args, kwargs),
                Object::BoundMethod(bound) => self.invoke_bound_kwargs(bound, args, kwargs),
                Object::UnboundMethod(unbound) => self.invoke_unbound_kwargs(unbound, args, kwargs),
                _ => Err(self.error(
                    "CTX302",
                    "value is not callable",
                    "القيمة غير قابلة للاستدعاء",
                )),
            },
            _ => Err(self.error(
                "CTX302",
                "value is not callable",
                "القيمة غير قابلة للاستدعاء",
            )),
        }
    }

    fn bind_arguments(
        &mut self,
        proto: u32,
        receiver: Option<Value>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(Vec<Value>, usize), RuntimeError> {
        let (arity, locals_count, variadic, defaults, param_names) = {
            let function = &self.module.functions[proto as usize];
            (
                function.arity as usize,
                function.locals,
                function.variadic,
                function.defaults.clone(),
                function.param_names.clone(),
            )
        };
        let fixed = if variadic {
            arity.saturating_sub(1)
        } else {
            arity
        };
        if args.len() > fixed && !variadic {
            return Err(self.error(
                "CTX302",
                "wrong number of arguments",
                "عدد الوسائط غير صحيح",
            ));
        }
        let mut slots: Vec<Option<Value>> = vec![None; fixed];
        for (index, value) in args.iter().take(fixed).enumerate() {
            slots[index] = Some(*value);
        }
        let rest = if variadic && args.len() > fixed {
            args[fixed..].to_vec()
        } else {
            Vec::new()
        };
        if !kwargs.is_empty() {
            if param_names.len() < arity {
                return Err(self.error(
                    "CTX302",
                    "this function does not accept keyword arguments",
                    "هذه الدالة لا تقبل وسائط مسمّاة",
                ));
            }
            for (name, value) in kwargs {
                let Some(index) = param_names.iter().position(|param| param == &name) else {
                    return Err(self.error(
                        "CTX302",
                        format!("unexpected keyword argument '{name}'"),
                        format!("وسيط مسمّى غير متوقع '{name}'"),
                    ));
                };
                if index >= fixed {
                    return Err(self.error(
                        "CTX302",
                        "cannot pass the variadic parameter by keyword",
                        "لا يمكن تمرير المعامل المتغير باسم",
                    ));
                }
                if slots[index].is_some() {
                    return Err(self.error(
                        "CTX302",
                        format!("multiple values for argument '{name}'"),
                        format!("قيم متعددة للوسيط '{name}'"),
                    ));
                }
                slots[index] = Some(value);
            }
        }
        let mut values = Vec::with_capacity(fixed + usize::from(variadic));
        for (index, slot) in slots.into_iter().enumerate() {
            let value = match slot {
                Some(value) => value,
                None => match defaults.get(index).and_then(|value| value.clone()) {
                    Some(constant) => self.constant_to_value(constant),
                    None => {
                        let message = param_names.get(index).map_or_else(
                            || "wrong number of arguments".to_string(),
                            |name| format!("missing argument '{name}'"),
                        );
                        let message_ar = param_names.get(index).map_or_else(
                            || "عدد الوسائط غير صحيح".to_string(),
                            |name| format!("الوسيط '{name}' مطلوب"),
                        );
                        return Err(self.error("CTX302", message, message_ar));
                    }
                },
            };
            values.push(value);
        }
        if variadic {
            let list = Value::Obj(self.alloc(Object::List(rest)));
            values.push(list);
        }
        let mut locals = vec![Value::Null; locals_count as usize];
        let offset = if let Some(receiver) = receiver {
            locals[0] = receiver;
            1
        } else {
            0
        };
        for (index, value) in values.into_iter().enumerate() {
            if let Some(slot) = locals.get_mut(offset + index) {
                *slot = value;
            }
        }
        Ok((locals, offset + arity))
    }

    fn constant_to_value(&mut self, constant: Constant) -> Value {
        match constant {
            Constant::Int(value) => Value::Int(value),
            Constant::Float(value) => Value::Float(value),
            Constant::Str(value) => Value::Obj(self.alloc(Object::Str(value))),
            Constant::Bool(value) => Value::Bool(value),
            Constant::Null => Value::Null,
        }
    }

    fn call_proto(
        &mut self,
        proto: u32,
        receiver: Option<Value>,
        args: Vec<Value>,
        constructor: bool,
        captures: Vec<Value>,
    ) -> Result<(), RuntimeError> {
        self.call_proto_kwargs(proto, receiver, args, constructor, captures, Vec::new())
    }

    fn call_proto_kwargs(
        &mut self,
        proto: u32,
        receiver: Option<Value>,
        args: Vec<Value>,
        constructor: bool,
        captures: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(), RuntimeError> {
        if self.frames.len() >= self.max_call_depth {
            return Err(self.error(
                "CTX312",
                format!(
                    "stack overflow: maximum call depth {} exceeded; raise it with --stack N",
                    self.max_call_depth
                ),
                format!(
                    "تجاوز سعة المكدس: تم بلوغ الحد الأقصى لعمق الاستدعاء ({}); ارفعه باستخدام --stack N",
                    self.max_call_depth
                ),
            ));
        }
        let (mut locals, capture_start) = self.bind_arguments(proto, receiver, args, kwargs)?;
        for (index, capture) in captures.into_iter().enumerate() {
            if let Some(slot) = locals.get_mut(capture_start + index) {
                *slot = capture;
            }
        }
        let base = self.stack.len();
        self.frames.push(Frame {
            function: proto,
            ip: 0,
            base,
            locals,
            constructor,
        });
        Ok(())
    }

    fn construct(&mut self, class: ObjId, args: Vec<Value>) -> Result<(), RuntimeError> {
        self.construct_kwargs(class, args, Vec::new())
    }

    fn construct_kwargs(
        &mut self,
        class: ObjId,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(), RuntimeError> {
        let init = self.lookup_method(class, "init");
        if init.is_none() && (!args.is_empty() || !kwargs.is_empty()) {
            return Err(self.error(
                "CTX302",
                "wrong number of arguments",
                "عدد الوسائط غير صحيح",
            ));
        }
        let instance = self.alloc(Object::Instance(InstanceValue {
            class,
            fields: Vec::new(),
        }));
        if let Some(method) = init {
            let Value::Obj(method_id) = method else {
                return Err(self.type_error("init is not callable"));
            };
            let Object::Function(function) = self.heap.get(method_id).clone() else {
                return Err(self.type_error("init is not callable"));
            };
            self.call_proto_kwargs(
                function.proto,
                Some(Value::Obj(instance)),
                args,
                true,
                Vec::new(),
                kwargs,
            )
        } else {
            self.stack.push(Value::Obj(instance));
            Ok(())
        }
    }

    fn invoke_bound(
        &mut self,
        bound: BoundMethodValue,
        args: Vec<Value>,
    ) -> Result<(), RuntimeError> {
        self.invoke_bound_kwargs(bound, args, Vec::new())
    }

    fn invoke_bound_kwargs(
        &mut self,
        bound: BoundMethodValue,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(), RuntimeError> {
        let Value::Obj(method_id) = bound.method else {
            return Err(self.type_error("value is not callable"));
        };
        let Object::Function(function) = self.heap.get(method_id).clone() else {
            return Err(self.type_error("value is not callable"));
        };
        if function.is_async {
            self.spawn_task_kwargs(
                function.proto,
                Some(Value::Obj(bound.receiver)),
                args,
                Vec::new(),
                kwargs,
            )
        } else {
            self.call_proto_kwargs(
                function.proto,
                Some(Value::Obj(bound.receiver)),
                args,
                false,
                Vec::new(),
                kwargs,
            )
        }
    }

    fn invoke_unbound(
        &mut self,
        unbound: UnboundMethodValue,
        args: Vec<Value>,
    ) -> Result<(), RuntimeError> {
        self.invoke_unbound_kwargs(unbound, args, Vec::new())
    }

    fn invoke_unbound_kwargs(
        &mut self,
        unbound: UnboundMethodValue,
        mut args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(), RuntimeError> {
        if args.is_empty() {
            return Err(self.error(
                "CTX302",
                "an unbound method needs the receiver as its first argument; call A.method(me, ...)",
                "الدالة غير المرتبطة تحتاج الكائن المستلم كأول وسيط؛ استدعها بالشكل A.method(me, ...)",
            ));
        }
        let receiver = args.remove(0);
        let Value::Obj(method_id) = unbound.method else {
            return Err(self.type_error("value is not callable"));
        };
        let Object::Function(function) = self.heap.get(method_id).clone() else {
            return Err(self.type_error("value is not callable"));
        };
        if function.is_async {
            self.spawn_task_kwargs(function.proto, Some(receiver), args, Vec::new(), kwargs)
        } else {
            self.call_proto_kwargs(
                function.proto,
                Some(receiver),
                args,
                false,
                Vec::new(),
                kwargs,
            )
        }
    }

    fn class_name(&self, class: ObjId) -> String {
        match self.heap.get(class) {
            Object::Class(class) => class.name.clone(),
            _ => "?".into(),
        }
    }

    fn lookup_method(&self, class: ObjId, name: &str) -> Option<Value> {
        let mut current = Some(class);
        let mut seen = HashSet::new();
        while let Some(id) = current {
            if !seen.insert(id) {
                return None;
            }
            match self.heap.get(id) {
                Object::Class(class) => {
                    if let Some((_, method)) = class
                        .methods
                        .iter()
                        .find(|(candidate, _)| candidate == name)
                    {
                        return Some(*method);
                    }
                    current = class.base;
                }
                _ => return None,
            }
        }
        None
    }

    fn call_method(
        &mut self,
        receiver: Value,
        name: &str,
        args: Vec<Value>,
    ) -> Result<(), RuntimeError> {
        if let Value::Obj(id) = receiver
            && matches!(self.heap.get(id), Object::Class(_) | Object::Instance(_))
        {
            let callee = self.get_prop(receiver, name)?;
            return self.invoke(callee, args);
        }
        if self.natives.contains_key(name) {
            let mut all = Vec::with_capacity(args.len() + 1);
            all.push(receiver);
            all.extend(args);
            return self.invoke_native(name, all);
        }
        Err(self.error(
            "CTX302",
            format!("value has no method '{name}'"),
            format!("القيمة لا تملك طريقة '{name}'"),
        ))
    }

    fn invoke_native(&mut self, name: &str, args: Vec<Value>) -> Result<(), RuntimeError> {
        self.invoke_native_kwargs(name, args, Vec::new())
    }

    fn invoke_native_kwargs(
        &mut self,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<(), RuntimeError> {
        let Some(native) = self.natives.get(name).copied() else {
            return Err(self.error(
                "CTX302",
                format!("value is not callable: no builtin named '{name}'"),
                format!("القيمة غير قابلة للاستدعاء: لا توجد دالة مدمجة باسم '{name}'"),
            ));
        };
        let (min, max) = (native.min_arity as usize, native.max_arity as usize);
        let args = if kwargs.is_empty() {
            args
        } else {
            let Some(params) = native.params else {
                return Err(self.error(
                    "CTX302",
                    format!("{name} does not accept keyword arguments"),
                    format!("{name} لا تقبل وسائط مسمّاة"),
                ));
            };
            let mut slots: Vec<Option<Value>> = vec![None; max];
            for (index, value) in args.into_iter().enumerate() {
                if index >= max {
                    return Err(self.error(
                        "CTX302",
                        format!("{name} expects at most {max} arguments"),
                        format!("{name} تتوقع على الأكثر {max} وسائط"),
                    ));
                }
                slots[index] = Some(value);
            }
            for (keyword, value) in kwargs {
                let Some(index) = params.iter().position(|param| param == &keyword) else {
                    return Err(self.error(
                        "CTX302",
                        format!("{name} has no parameter named '{keyword}'"),
                        format!("{name} لا تملك معاملًا باسم '{keyword}'"),
                    ));
                };
                if index >= max {
                    return Err(self.error(
                        "CTX302",
                        format!("{name} has no parameter named '{keyword}'"),
                        format!("{name} لا تملك معاملًا باسم '{keyword}'"),
                    ));
                }
                if slots[index].is_some() {
                    return Err(self.error(
                        "CTX302",
                        format!("multiple values for argument '{keyword}'"),
                        format!("قيم متعددة للوسيط '{keyword}'"),
                    ));
                }
                slots[index] = Some(value);
            }
            let mut ordered = Vec::with_capacity(max);
            for index in 0..max {
                match slots[index] {
                    Some(value) => ordered.push(value),
                    None => {
                        if index < min || slots[index + 1..].iter().any(Option::is_some) {
                            let label = params.get(index).copied().unwrap_or("argument");
                            return Err(self.error(
                                "CTX302",
                                format!("{name} is missing argument '{label}'"),
                                format!("{name} تفتقد الوسيط '{label}'"),
                            ));
                        }
                        break;
                    }
                }
            }
            ordered
        };
        if args.len() < min || args.len() > max {
            let expected = if min == max {
                format!("{min} argument{}", if min == 1 { "" } else { "s" })
            } else {
                format!("{min} to {max} arguments")
            };
            return Err(self.error(
                "CTX302",
                format!("{name} expects {expected}, got {}", args.len()),
                format!("{name} تتوقع {expected}، وتم تمرير {}", args.len()),
            ));
        }
        self.check_deadline_now()?;
        let call = std::panic::AssertUnwindSafe(|| (native.function)(self, &args));
        let value = std::panic::catch_unwind(call).map_err(|payload| {
            let detail = payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "native panicked".to_string());
            self.error(
                "CTX399",
                format!("internal error in {name}: {detail}"),
                format!("خطأ داخلي في {name}: {detail}"),
            )
        })??;
        self.check_deadline_now()?;
        self.stack.push(value);
        Ok(())
    }

    pub fn iterate(&mut self, value: Value) -> Result<Value, RuntimeError> {
        let Value::Obj(id) = value else {
            return Err(self.type_error("for loop expects a list, string or dictionary"));
        };
        let chars = match self.heap.get(id) {
            Object::Str(text) => Some(text.chars().collect::<Vec<_>>()),
            _ => None,
        };
        if let Some(chars) = chars {
            if chars.len() > MAX_COLLECTION_ITEMS {
                return Err(self.error(
                    "CTX314",
                    format!(
                        "string iteration exceeds the {} item limit",
                        MAX_COLLECTION_ITEMS
                    ),
                    format!("تكرار النص يتجاوز حد {} عنصر", MAX_COLLECTION_ITEMS),
                ));
            }
            let values = chars
                .into_iter()
                .map(|ch| self.alloc_string(ch.to_string()))
                .collect();
            return Ok(Value::Obj(self.alloc(Object::List(values))));
        }
        let tensor = match self.heap.get(id) {
            Object::Native(native) => native.downcast_ref::<Tensor>().cloned(),
            _ => None,
        };
        if let Some(tensor) = tensor {
            let count = tensor.shape().first().copied().unwrap_or(0);
            let mut values = Vec::with_capacity(count);
            for index in 0..count {
                let row = tensor
                    .get(&[index as isize])
                    .map_err(|message| self.error("CTX304", message, "فهرس Tensor غير صالح"))?;
                values.push(match row.scalar_value() {
                    Some(value) if row.dtype() == crate::DType::I64 => Value::Int(value as i64),
                    Some(value) => Value::Float(value),
                    None => self.alloc_tensor(row),
                });
            }
            return Ok(Value::Obj(self.alloc(Object::List(values))));
        }
        let values: Vec<Value> = match self.heap.get(id) {
            Object::List(items) => items.clone(),
            Object::Dict(entries) | Object::Set(entries) => {
                entries.iter().map(|(key, _)| *key).collect()
            }
            _ => {
                return Err(self.type_error("for loop expects a list, string or dictionary"));
            }
        };
        Ok(Value::Obj(self.alloc(Object::List(values))))
    }

    fn pop(&mut self) -> Result<Value, RuntimeError> {
        if let Some(value) = self.stack.pop() {
            Ok(value)
        } else {
            Err(self.error("CTX302", "stack underflow", "نقص في المكدس"))
        }
    }

    fn alloc(&mut self, object: Object) -> ObjId {
        self.allocations += 1;
        self.heap.alloc(object)
    }

    fn constant_value(&mut self, function: u32, index: u32) -> Result<Value, RuntimeError> {
        let constant = self.module.functions[function as usize]
            .constants
            .get(index as usize)
            .cloned()
            .ok_or_else(|| {
                self.error(
                    "CTX302",
                    "constant index out of range",
                    "فهرس ثابت غير صالح",
                )
            })?;
        Ok(match constant {
            Constant::Int(value) => Value::Int(value),
            Constant::Float(value) => Value::Float(value),
            Constant::Str(value) => Value::Obj(self.alloc(Object::Str(value))),
            Constant::Bool(value) => Value::Bool(value),
            Constant::Null => Value::Null,
        })
    }

    fn prop_name(&mut self, function: u32, index: u32) -> Result<String, RuntimeError> {
        let constant = self.module.functions[function as usize]
            .constants
            .get(index as usize)
            .cloned()
            .ok_or_else(|| {
                self.error("CTX302", "property name out of range", "اسم خاصية غير صالح")
            })?;
        match constant {
            Constant::Str(name) => Ok(name),
            _ => Err(self.error(
                "CTX302",
                "property name must be a string",
                "اسم الخاصية يجب أن يكون نصًا",
            )),
        }
    }

    fn binary(&mut self, op: Op) -> Result<(), RuntimeError> {
        let right = self.pop()?;
        let left = self.pop()?;
        if let Some(value) = self.tensor_binary(op, left, right)? {
            self.stack.push(value);
            return Ok(());
        }
        if let Some(value) = self.decimal_binary(op, left, right)? {
            self.stack.push(value);
            return Ok(());
        }
        if let Some(value) = self.try_operator(op, left, right)? {
            self.stack.push(value);
            return Ok(());
        }
        let value = match op {
            Op::Add => self.add(left, right)?,
            Op::Sub => self.sub(left, right)?,
            Op::Mul => self.mul(left, right)?,
            Op::Div => self.div(left, right)?,
            Op::FloorDiv => self.floor_div(left, right)?,
            Op::Mod => self.modulo(left, right)?,
            Op::Pow => self.pow(left, right)?,
            Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr => {
                self.bitwise(op, left, right)?
            }
            Op::Eq => Value::Bool(self.values_equal(left, right)),
            Op::Ne => Value::Bool(!self.values_equal(left, right)),
            Op::Lt | Op::Le | Op::Gt | Op::Ge => self.compare(op, left, right)?,
            Op::In => Value::Bool(self.contains(right, left)?),
            Op::NotIn => Value::Bool(!self.contains(right, left)?),
            _ => unreachable!(),
        };
        self.stack.push(value);
        Ok(())
    }

    fn tensor_clone(&self, value: Value) -> Option<Tensor> {
        let Value::Obj(id) = value else {
            return None;
        };
        let Object::Native(native) = self.heap.get(id) else {
            return None;
        };
        native.downcast_ref::<Tensor>().cloned()
    }

    fn tensor_scalar(&self, value: Value) -> Option<f64> {
        match value {
            Value::Int(value) => Some(value as f64),
            Value::Float(value) => Some(value),
            Value::Obj(id) => match self.heap.get(id) {
                Object::Decimal(value) => Some(value.to_f64()),
                _ => None,
            },
            _ => None,
        }
    }

    fn alloc_tensor(&mut self, tensor: Tensor) -> Value {
        Value::Obj(self.alloc(Object::Native(crate::NativeValue::new("tensor", tensor))))
    }

    fn tensor_binary(
        &mut self,
        op: Op,
        left: Value,
        right: Value,
    ) -> Result<Option<Value>, RuntimeError> {
        let left_tensor = self.tensor_clone(left);
        let right_tensor = self.tensor_clone(right);
        if left_tensor.is_none() && right_tensor.is_none() {
            return Ok(None);
        }
        if matches!(op, Op::Eq | Op::Ne) {
            let equal = match (left_tensor.as_ref(), right_tensor.as_ref()) {
                (Some(left), Some(right)) => left == right,
                _ => false,
            };
            return Ok(Some(Value::Bool(if op == Op::Eq { equal } else { !equal })));
        }
        let left = match left_tensor {
            Some(tensor) => tensor,
            None => Tensor::scalar(self.tensor_scalar(left).ok_or_else(|| {
                self.type_error("tensor arithmetic expects a number on the other side")
            })?),
        };
        let right = match right_tensor {
            Some(tensor) => tensor,
            None => Tensor::scalar(self.tensor_scalar(right).ok_or_else(|| {
                self.type_error("tensor arithmetic expects a number on the other side")
            })?),
        };
        let name = match op {
            Op::Add => "add",
            Op::Sub => "sub",
            Op::Mul => "mul",
            Op::Div => "div",
            Op::Pow => "pow",
            Op::Mod => "mod",
            Op::MatMul => {
                let tensor = left
                    .matmul(&right)
                    .map_err(|message| self.error("CTX302", message, "أبعاد Tensor غير متوافقة"))?;
                return Ok(Some(self.alloc_tensor(tensor)));
            }
            _ => return Err(self.type_error("unsupported tensor operator")),
        };
        let tensor = left
            .broadcast_binary(&right, name)
            .map_err(|message| self.error("CTX302", message, "أبعاد Tensor غير متوافقة"))?;
        Ok(Some(self.alloc_tensor(tensor)))
    }

    fn decimal_of(&self, value: Value) -> Option<crate::DecimalValue> {
        match value {
            Value::Int(value) => crate::DecimalValue::new(value, 0),
            Value::Float(value) => crate::DecimalValue::from_f64(value),
            Value::Obj(id) => match self.heap.get(id) {
                Object::Decimal(value) => Some(*value),
                _ => None,
            },
            _ => None,
        }
    }

    fn is_decimal(&self, value: Value) -> bool {
        matches!(value, Value::Obj(id) if matches!(self.heap.get(id), Object::Decimal(_)))
    }

    fn decimal_binary(
        &mut self,
        op: Op,
        left: Value,
        right: Value,
    ) -> Result<Option<Value>, RuntimeError> {
        if !self.is_decimal(left) && !self.is_decimal(right) {
            return Ok(None);
        }
        let (Some(left), Some(right)) = (self.decimal_of(left), self.decimal_of(right)) else {
            return Err(self.type_error("decimal arithmetic expects numbers"));
        };
        let ordering = left.cmp_decimal(right);
        let value = match op {
            Op::Eq => Some(Value::Bool(ordering.is_eq())),
            Op::Ne => Some(Value::Bool(!ordering.is_eq())),
            Op::Lt => Some(Value::Bool(ordering.is_lt())),
            Op::Le => Some(Value::Bool(ordering.is_le())),
            Op::Gt => Some(Value::Bool(ordering.is_gt())),
            Op::Ge => Some(Value::Bool(ordering.is_ge())),
            Op::Add => left
                .checked_add(right)
                .map(|value| self.alloc_decimal(value)),
            Op::Sub => left
                .checked_sub(right)
                .map(|value| self.alloc_decimal(value)),
            Op::Mul => left
                .checked_mul(right)
                .map(|value| self.alloc_decimal(value)),
            Op::Div => left
                .checked_div(right)
                .map(|value| self.alloc_decimal(value)),
            Op::FloorDiv => left
                .checked_floor_div(right)
                .map(|value| self.alloc_decimal(value)),
            Op::Mod => left
                .checked_rem(right)
                .map(|value| self.alloc_decimal(value)),
            Op::Pow => {
                if right.scale != 0 {
                    return Err(self.runtime_error(
                        "CTX302",
                        "decimal exponent must be an integer; convert to float for fractional powers",
                        "أس العدد العشري يجب أن يكون صحيحًا؛ استخدم float للأسس الكسرية",
                    ));
                }
                left.checked_pow(right.minor)
                    .map(|value| self.alloc_decimal(value))
            }
            _ => return Err(self.type_error("operator is not defined for decimals")),
        };
        match value {
            Some(value) => Ok(Some(value)),
            None => Err(self.runtime_error(
                "CTX302",
                "decimal overflow or division by zero",
                "تجاوز عشري أو قسمة على صفر",
            )),
        }
    }

    fn alloc_decimal(&mut self, value: crate::DecimalValue) -> Value {
        Value::Obj(self.alloc(Object::Decimal(value)))
    }

    fn try_operator(
        &mut self,
        op: Op,
        left: Value,
        right: Value,
    ) -> Result<Option<Value>, RuntimeError> {
        let Some(name) = operator_method(op) else {
            return Ok(None);
        };
        if let Some(value) = self.call_operator_method(left, name, right)? {
            return Ok(Some(value));
        }
        if op == Op::Ne
            && let Some(value) = self.call_operator_method(left, "__eq__", right)?
        {
            return Ok(Some(Value::Bool(!self.is_truthy(value))));
        }
        if let Some(reflected) = operator_reflected(op)
            && let Some(value) = self.call_operator_method(right, reflected, left)?
        {
            return Ok(Some(value));
        }
        Ok(None)
    }

    fn call_operator_method(
        &mut self,
        receiver: Value,
        name: &str,
        argument: Value,
    ) -> Result<Option<Value>, RuntimeError> {
        let Value::Obj(id) = receiver else {
            return Ok(None);
        };
        let Object::Instance(instance) = self.heap.get(id) else {
            return Ok(None);
        };
        let class = instance.class;
        let Some(method) = self.lookup_method(class, name) else {
            return Ok(None);
        };
        let bound = self.alloc(Object::BoundMethod(BoundMethodValue {
            receiver: id,
            method,
        }));
        self.call_value(Value::Obj(bound), vec![argument]).map(Some)
    }

    fn bitwise(&mut self, op: Op, left: Value, right: Value) -> Result<Value, RuntimeError> {
        let (Value::Int(left), Value::Int(right)) = (left, right) else {
            return Err(self.type_error("bitwise operators expect integers"));
        };
        match op {
            Op::BitAnd => Ok(Value::Int(left & right)),
            Op::BitOr => Ok(Value::Int(left | right)),
            Op::BitXor => Ok(Value::Int(left ^ right)),
            Op::Shl | Op::Shr => {
                if !(0..64).contains(&right) {
                    return Err(self.error(
                        "CTX302",
                        "shift amount must be between 0 and 63",
                        "مقدار الإزاحة يجب أن يكون بين 0 و63",
                    ));
                }
                let shift = right as u32;
                if op == Op::Shl {
                    left.checked_shl(shift)
                        .map(Value::Int)
                        .ok_or_else(|| self.error("CTX302", "shift overflow", "تجاوز في الإزاحة"))
                } else {
                    Ok(Value::Int(left >> shift))
                }
            }
            _ => unreachable!("bitwise op"),
        }
    }

    fn add(&mut self, left: Value, right: Value) -> Result<Value, RuntimeError> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => a
                .checked_add(b)
                .map(Value::Int)
                .ok_or_else(|| self.overflow()),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 + b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + b as f64)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
            (Value::Obj(a), Value::Obj(b)) => {
                let left = match self.heap.get(a) {
                    Object::Str(value) => value.clone(),
                    _ => return Err(self.add_type_error(Value::Obj(a), Value::Obj(b))),
                };
                let right = match self.heap.get(b) {
                    Object::Str(value) => value.clone(),
                    _ => return Err(self.add_type_error(Value::Obj(a), Value::Obj(b))),
                };
                const MAX_STRING_BYTES: usize = 64 * 1024 * 1024;
                let total = left
                    .len()
                    .checked_add(right.len())
                    .filter(|length| *length <= MAX_STRING_BYTES)
                    .ok_or_else(|| {
                        self.error(
                            "CTX314",
                            "string size limit exceeded (67108864 bytes)",
                            "تم تجاوز حد حجم النص (67108864 بايت)",
                        )
                    })?;
                let mut combined = String::with_capacity(total);
                combined.push_str(&left);
                combined.push_str(&right);
                let value = Value::Obj(self.alloc(Object::Str(combined)));
                Ok(value)
            }
            _ => Err(self.add_type_error(left, right)),
        }
    }

    fn add_type_error(&self, left: Value, right: Value) -> RuntimeError {
        let name = self
            .callable_name(left)
            .or_else(|| self.callable_name(right));
        match name {
            Some(name) => self.type_error(&format!(
                "cannot add a function value; did you mean `{name}()`?"
            )),
            None => self.type_error("cannot add these values"),
        }
    }

    fn callable_name(&self, value: Value) -> Option<String> {
        let Value::Obj(id) = value else {
            return None;
        };
        let proto = match self.heap.get(id) {
            Object::Function(function) => function.proto,
            Object::Closure(closure) => closure.proto,
            _ => return None,
        };
        self.module
            .functions
            .get(proto as usize)
            .map(|proto| proto.name.clone())
    }

    fn sub(&self, left: Value, right: Value) -> Result<Value, RuntimeError> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => a
                .checked_sub(b)
                .map(Value::Int)
                .ok_or_else(|| self.overflow()),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 - b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a - b as f64)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a - b)),
            _ => Err(self.type_error("cannot subtract these values")),
        }
    }

    fn mul(&mut self, left: Value, right: Value) -> Result<Value, RuntimeError> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => a
                .checked_mul(b)
                .map(Value::Int)
                .ok_or_else(|| self.overflow()),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 * b)),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a * b as f64)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a * b)),
            (Value::Obj(id), Value::Int(count)) => self.repeat_string(id, count),
            (Value::Int(count), Value::Obj(id)) => self.repeat_string(id, count),
            _ => Err(self.type_error("cannot multiply these values")),
        }
    }

    fn repeat_string(&mut self, id: ObjId, count: i64) -> Result<Value, RuntimeError> {
        let text = match self.heap_get(id) {
            Object::Str(text) => text.clone(),
            _ => return Err(self.type_error("cannot multiply these values")),
        };
        if !(0..=1_000_000).contains(&count) {
            return Err(self.error(
                "CTX314",
                "string repeat count exceeds the 1000000 item limit",
                "عدد تكرار النص يتجاوز حد 1000000 عنصر",
            ));
        }
        let total = text
            .len()
            .checked_mul(count as usize)
            .filter(|length| *length <= 64 * 1024 * 1024)
            .ok_or_else(|| self.type_error("string repeat result is too large"))?;
        let mut result = String::with_capacity(total);
        for _ in 0..count {
            result.push_str(&text);
        }
        Ok(self.alloc_string(result))
    }

    fn div(&self, left: Value, right: Value) -> Result<Value, RuntimeError> {
        let (a, b) = self.numbers(left, right)?;
        if b == 0.0 {
            return Err(self.error("CTX301", "division by zero", "قسمة على صفر"));
        }
        Ok(Value::Float(a / b))
    }

    fn floor_div(&self, left: Value, right: Value) -> Result<Value, RuntimeError> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => {
                if b == 0 {
                    return Err(self.error("CTX301", "division by zero", "قسمة على صفر"));
                }
                let mut quotient = a.checked_div(b).ok_or_else(|| self.overflow())?;
                let remainder = a.checked_rem(b).ok_or_else(|| self.overflow())?;
                if remainder != 0 && (remainder < 0) != (b < 0) {
                    quotient -= 1;
                }
                Ok(Value::Int(quotient))
            }
            _ => {
                let (a, b) = self.numbers(left, right)?;
                if b == 0.0 {
                    return Err(self.error("CTX301", "division by zero", "قسمة على صفر"));
                }
                Ok(Value::Float((a / b).floor()))
            }
        }
    }

    fn modulo(&self, left: Value, right: Value) -> Result<Value, RuntimeError> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => {
                if b == 0 {
                    return Err(self.error("CTX301", "division by zero", "قسمة على صفر"));
                }
                let mut remainder = a.checked_rem(b).ok_or_else(|| self.overflow())?;
                if remainder != 0 && (remainder < 0) != (b < 0) {
                    remainder += b;
                }
                Ok(Value::Int(remainder))
            }
            _ => {
                let (a, b) = self.numbers(left, right)?;
                if b == 0.0 {
                    return Err(self.error("CTX301", "division by zero", "قسمة على صفر"));
                }
                Ok(Value::Float(a - b * (a / b).floor()))
            }
        }
    }

    fn pow(&self, left: Value, right: Value) -> Result<Value, RuntimeError> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) if b >= 0 => {
                let exponent = u32::try_from(b).map_err(|_| self.overflow())?;
                a.checked_pow(exponent)
                    .map(Value::Int)
                    .ok_or_else(|| self.overflow())
            }
            _ => {
                let (a, b) = self.numbers(left, right)?;
                if a == 0.0 && b < 0.0 {
                    return Err(self.error("CTX301", "division by zero", "قسمة على صفر"));
                }
                Ok(Value::Float(a.powf(b)))
            }
        }
    }

    fn neg(&self, value: Value) -> Result<Value, RuntimeError> {
        match value {
            Value::Int(value) => value
                .checked_neg()
                .map(Value::Int)
                .ok_or_else(|| self.overflow()),
            Value::Float(value) => Ok(Value::Float(-value)),
            _ => Err(self.type_error("cannot negate this value")),
        }
    }

    fn compare(&self, op: Op, left: Value, right: Value) -> Result<Value, RuntimeError> {
        let result = match (left, right) {
            (Value::Int(a), Value::Int(b)) => compare_ordering(a.cmp(&b), op),
            (Value::Int(a), Value::Float(b)) => (a as f64)
                .partial_cmp(&b)
                .is_some_and(|ordering| compare_ordering(ordering, op)),
            (Value::Float(a), Value::Int(b)) => a
                .partial_cmp(&(b as f64))
                .is_some_and(|ordering| compare_ordering(ordering, op)),
            (Value::Float(a), Value::Float(b)) => a
                .partial_cmp(&b)
                .is_some_and(|ordering| compare_ordering(ordering, op)),
            (Value::Obj(a), Value::Obj(b)) => {
                let left_text = match self.heap.get(a) {
                    Object::Str(value) => value.clone(),
                    _ => return Err(self.comparison_error(left, right, op)),
                };
                let right_text = match self.heap.get(b) {
                    Object::Str(value) => value.clone(),
                    _ => return Err(self.comparison_error(left, right, op)),
                };
                compare_ordering(left_text.cmp(&right_text), op)
            }
            _ => return Err(self.comparison_error(left, right, op)),
        };
        Ok(Value::Bool(result))
    }

    fn comparison_error(&self, left: Value, right: Value, op: Op) -> RuntimeError {
        let op = match op {
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Gt => ">",
            Op::Ge => ">=",
            _ => "?",
        };
        self.type_error(&format!(
            "cannot compare {} and {} ({} {} {})",
            self.type_name(left),
            self.type_name(right),
            self.format_value(left, 0),
            op,
            self.format_value(right, 0),
        ))
    }

    fn numbers(&self, left: Value, right: Value) -> Result<(f64, f64), RuntimeError> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok((a as f64, b as f64)),
            (Value::Int(a), Value::Float(b)) => Ok((a as f64, b)),
            (Value::Float(a), Value::Int(b)) => Ok((a, b as f64)),
            (Value::Float(a), Value::Float(b)) => Ok((a, b)),
            _ => Err(self.type_error("expected numbers")),
        }
    }

    pub fn contains(&self, container: Value, needle: Value) -> Result<bool, RuntimeError> {
        match container {
            Value::Obj(id) => match self.heap.get(id) {
                Object::List(items) => {
                    Ok(items.iter().any(|item| self.values_equal(*item, needle)))
                }
                Object::Str(text) => match needle {
                    Value::Obj(needle_id) => match self.heap.get(needle_id) {
                        Object::Str(needle) => Ok(text.contains(needle.as_str())),
                        _ => Err(self.type_error("in on a string expects a string on the left")),
                    },
                    _ => Err(self.type_error("in on a string expects a string on the left")),
                },
                Object::Dict(dict) | Object::Set(dict) => {
                    Ok(self.dict_find(dict, needle).is_some())
                }
                _ => Err(self.type_error("in expects a list, dict or string on the right")),
            },
            _ => Err(self.type_error("in expects a list, dict or string on the right")),
        }
    }

    pub fn values_equal(&self, left: Value, right: Value) -> bool {
        self.values_equal_seen(left, right, &mut HashSet::new())
    }

    pub fn dict_find(&self, dict: &DictValue, key: Value) -> Option<usize> {
        dict.find_index(
            key,
            |candidate| self.dict_key_hash(candidate),
            |left, right| self.dict_keys_equal(left, right),
        )
    }

    /// Hash used by `DictValue`'s index; `None` means the value is not hashable.
    pub fn hash_key(&self, key: Value) -> Option<u64> {
        self.dict_key_hash(key)
    }

    pub fn keys_equal(&self, left: Value, right: Value) -> bool {
        self.dict_keys_equal(left, right)
    }

    pub fn dict_find_in(&self, id: ObjId, key: Value) -> Option<usize> {
        match self.heap.get(id) {
            Object::Dict(dict) => self.dict_find(dict, key),
            _ => None,
        }
    }

    pub fn dict_get(&self, id: ObjId, key: Value) -> Option<Value> {
        let Object::Dict(dict) = self.heap.get(id) else {
            return None;
        };
        self.dict_find(dict, key).map(|position| dict[position].1)
    }

    pub fn dict_remove(&mut self, id: ObjId, key: Value) -> bool {
        let Some(position) = self.dict_find_in(id, key) else {
            return false;
        };
        self.heap.mutate(id, |object| match object {
            Object::Dict(dict) => dict.remove_at(position).is_some(),
            _ => false,
        })
    }

    pub fn dict_set(&mut self, id: ObjId, key: Value, value: Value) {
        let position = self.dict_find_in(id, key);
        let key_hash = if position.is_none() {
            self.dict_key_hash(key)
        } else {
            None
        };
        self.heap.mutate(id, |object| {
            let Object::Dict(dict) = object else {
                unreachable!("dict object changed between lookup and update");
            };
            if let Some(position) = position {
                dict.set_value(position, value);
            } else {
                dict.push_with_hash(key, value, key_hash);
            }
        });
    }

    /// Hash a dictionary key when its equality is hash-compatible.
    ///
    /// - `Int` and `Float` share one hash domain because `values_equal` treats
    ///   `1` and `1.0` as equal. Integer keys are hashed through `f64`, so
    ///   integers above 2^53 can collide; the bucket scan still compares them
    ///   exactly.
    /// - `-0.0` is normalised to `0.0`, matching numeric equality. All NaN
    ///   payloads normalise to one bit pattern so a NaN key can be found again;
    ///   `nan == nan` remains false in expressions.
    /// - Strings hash by content, not object identity. Other object kinds hash
    ///   by object id because only identity equality applies to them.
    /// - Lists and dictionaries return `None`; their structural equality can
    ///   recurse through cycles, so they stay on the linear exotic path.
    fn dict_key_hash(&self, key: Value) -> Option<u64> {
        let mut hasher = FxHasher::default();
        match key {
            Value::Null => 0u8.hash(&mut hasher),
            Value::Bool(value) => {
                1u8.hash(&mut hasher);
                value.hash(&mut hasher);
            }
            Value::Int(value) => {
                2u8.hash(&mut hasher);
                value.hash(&mut hasher);
            }
            Value::Float(value) => {
                2u8.hash(&mut hasher);
                let value = if value == 0.0 {
                    0.0
                } else if value.is_nan() {
                    f64::NAN
                } else {
                    value
                };
                // Integral floats equal their integer counterparts, so they
                // must share a hash. Hashing raw f64 bits for those leaves the
                // low 52 bits zero and collapses every integer into one
                // HashMap bucket, turning inserts quadratic.
                if value.fract() == 0.0 && value.abs() <= 2f64.powi(63) {
                    (value as i64).hash(&mut hasher);
                } else {
                    value.to_bits().hash(&mut hasher);
                }
            }
            Value::Obj(id) => match self.heap.get(id) {
                Object::Str(text) => {
                    3u8.hash(&mut hasher);
                    text.hash(&mut hasher);
                }
                Object::List(_) | Object::Dict(_) | Object::Set(_) | Object::Decimal(_) => {
                    return None;
                }
                _ => {
                    4u8.hash(&mut hasher);
                    id.hash(&mut hasher);
                }
            },
        }
        Some(hasher.finish())
    }

    fn dict_keys_equal(&self, left: Value, right: Value) -> bool {
        match (left, right) {
            (Value::Float(a), Value::Float(b)) if a.is_nan() && b.is_nan() => true,
            _ => self.values_equal(left, right),
        }
    }

    fn values_equal_seen(&self, left: Value, right: Value, seen: &mut HashSet<(u32, u32)>) -> bool {
        match (left, right) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) => a as f64 == b,
            (Value::Float(a), Value::Int(b)) => a == b as f64,
            (Value::Int(_) | Value::Float(_), Value::Obj(_))
            | (Value::Obj(_), Value::Int(_) | Value::Float(_))
                if self.is_decimal(if matches!(left, Value::Obj(_)) {
                    left
                } else {
                    right
                }) =>
            {
                let (Some(decimal), Some(number)) = (self.decimal_of(left), self.decimal_of(right))
                else {
                    return false;
                };
                decimal.cmp_decimal(number).is_eq()
            }
            (Value::Obj(a), Value::Obj(b)) => {
                if a == b {
                    return true;
                }
                if !seen.insert((a.0, b.0)) {
                    return true;
                }
                match (self.heap.get(a), self.heap.get(b)) {
                    (Object::Str(a), Object::Str(b)) => a == b,
                    (Object::Decimal(a), Object::Decimal(b)) => a.cmp_decimal(*b).is_eq(),
                    (Object::Native(a), Object::Native(b)) => {
                        match (a.downcast_ref::<Tensor>(), b.downcast_ref::<Tensor>()) {
                            (Some(a), Some(b)) => a == b,
                            _ => false,
                        }
                    }
                    (Object::List(a), Object::List(b)) => {
                        a.len() == b.len()
                            && a.iter()
                                .zip(b.iter())
                                .all(|(a, b)| self.values_equal_seen(*a, *b, seen))
                    }
                    (Object::Dict(a) | Object::Set(a), Object::Dict(b) | Object::Set(b)) => {
                        a.len() == b.len()
                            && a.iter().all(|(key, value)| {
                                b.iter()
                                    .find(|(candidate, _)| {
                                        self.values_equal_seen(*key, *candidate, seen)
                                    })
                                    .is_some_and(|(_, candidate)| {
                                        self.values_equal_seen(*value, *candidate, seen)
                                    })
                            })
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn index(&mut self, object: Value, index: Value) -> Result<Value, RuntimeError> {
        let Value::Obj(id) = object else {
            return Err(self.type_error("value is not indexable"));
        };
        let text = match self.heap.get(id) {
            Object::Str(text) => {
                let index = self.integer(index)?;
                let index = normalize_index(index, text.chars().count());
                Some(
                    text.chars()
                        .nth(index)
                        .map(|ch| ch.to_string())
                        .ok_or_else(|| self.index_error())?,
                )
            }
            _ => None,
        };
        if let Some(text) = text {
            return Ok(Value::Obj(self.alloc(Object::Str(text))));
        }
        match self.heap.get(id) {
            Object::Native(native) => {
                let Some(tensor) = native.downcast_ref::<Tensor>() else {
                    return Err(self.type_error("value is not indexable"));
                };
                let indices = match index {
                    Value::Int(value) => vec![value],
                    Value::Obj(list_id) => match self.heap.get(list_id) {
                        Object::List(items) => {
                            let mut indices = Vec::with_capacity(items.len());
                            for item in items {
                                indices.push(self.integer(*item)?);
                            }
                            indices
                        }
                        _ => return Err(self.type_error("tensor index must be an integer or list")),
                    },
                    _ => return Err(self.type_error("tensor index must be an integer or list")),
                };
                let indices: Vec<isize> = indices.into_iter().map(|value| value as isize).collect();
                let tensor = tensor
                    .get(&indices)
                    .map_err(|message| self.error("CTX304", message, "فهرس Tensor غير صالح"))?;
                if let Some(value) = tensor.scalar_value() {
                    return Ok(match tensor.dtype() {
                        crate::DType::I64 => Value::Int(value as i64),
                        _ => Value::Float(value),
                    });
                }
                Ok(self.alloc_tensor(tensor))
            }
            Object::List(items) => {
                let index = self.integer(index)?;
                let index = normalize_index(index, items.len());
                items.get(index).copied().ok_or_else(|| self.index_error())
            }
            Object::Dict(entries) => self
                .dict_find(entries, index)
                .map(|position| entries[position].1)
                .ok_or_else(|| {
                    let key = self.format_value(index, 0);
                    self.error(
                        "CTX304",
                        format!("key not found: {key}"),
                        format!("المفتاح غير موجود: {key}"),
                    )
                }),
            _ => Err(self.type_error("value is not indexable")),
        }
    }

    fn set_index(&mut self, object: Value, index: Value, value: Value) -> Result<(), RuntimeError> {
        let Value::Obj(id) = object else {
            return Err(self.type_error("value is not indexable"));
        };
        let position = match self.heap.get(id) {
            Object::List(items) => {
                let index = self.integer(index)?;
                let position = normalize_index(index, items.len());
                if position >= items.len() {
                    return Err(self.index_error());
                }
                position
            }
            Object::Dict(_) => {
                self.dict_set(id, index, value);
                return Ok(());
            }
            _ => return Err(self.type_error("value is not indexable")),
        };
        self.heap.mutate(id, |object| {
            let Object::List(items) = object else {
                unreachable!("heap object changed between lookup and update");
            };
            items[position] = value;
        });
        Ok(())
    }

    fn get_prop(&mut self, object: Value, name: &str) -> Result<Value, RuntimeError> {
        if name == "len" {
            return match object {
                Value::Obj(id) => match self.heap.get(id) {
                    Object::List(items) => Ok(Value::Int(items.len() as i64)),
                    Object::Dict(entries) | Object::Set(entries) => {
                        Ok(Value::Int(entries.len() as i64))
                    }
                    Object::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
                    Object::Native(native) => native
                        .downcast_ref::<Tensor>()
                        .map(|tensor| {
                            Value::Int(tensor.shape().first().copied().unwrap_or(0) as i64)
                        })
                        .ok_or_else(|| self.type_error("value has no length")),
                    _ => Err(self.type_error("value has no length")),
                },
                _ => Err(self.type_error("value has no length")),
            };
        }
        let Value::Obj(id) = object else {
            return Err(self.type_error("value has no properties"));
        };
        if matches!(self.heap.get(id), Object::Dict(_)) {
            let key = self.alloc_string(name.to_string());
            let Object::Dict(entries) = self.heap.get(id) else {
                unreachable!("dict object changed during property lookup");
            };
            return self
                .dict_find(entries, key)
                .map(|position| entries[position].1)
                .ok_or_else(|| self.error("CTX304", "property not found", "الخاصية غير موجودة"));
        }
        if let Object::Class(class) = self.heap.get(id) {
            let class_name = class.name.clone();
            if let Some(method) = self.lookup_method(id, name) {
                return Ok(Value::Obj(
                    self.alloc(Object::UnboundMethod(UnboundMethodValue { method })),
                ));
            }
            return Err(self.error(
                "CTX302",
                format!(
                    "class '{class_name}' has no method '{name}'; methods are reached on an instance"
                ),
                format!("الصنف '{class_name}' لا يملك دالة '{name}'؛ تُستدعى الدوال عبر كائن"),
            ));
        }
        let (class, field) = match self.heap.get(id) {
            Object::Instance(instance) => (
                instance.class,
                instance
                    .fields
                    .iter()
                    .find(|(candidate, _)| candidate == name)
                    .map(|(_, value)| *value),
            ),
            _ => return Err(self.type_error("value has no properties")),
        };
        if let Some(value) = field {
            return Ok(value);
        }
        if let Some(method) = self.lookup_method(class, name) {
            return Ok(Value::Obj(self.alloc(Object::BoundMethod(
                BoundMethodValue {
                    receiver: id,
                    method,
                },
            ))));
        }
        Err(self.error("CTX304", "property not found", "الخاصية غير موجودة"))
    }

    fn set_prop(&mut self, object: Value, name: &str, value: Value) -> Result<(), RuntimeError> {
        let Value::Obj(id) = object else {
            return Err(self.type_error("value has no properties"));
        };
        if matches!(self.heap.get(id), Object::Dict(_)) {
            let key = self.alloc_string(name.to_string());
            self.dict_set(id, key, value);
            return Ok(());
        }
        if !matches!(self.heap.get(id), Object::Instance(_)) {
            return Err(self.type_error("value has no properties"));
        }
        self.heap.mutate(id, |object| {
            let Object::Instance(instance) = object else {
                unreachable!("instance object changed between lookup and update");
            };
            if let Some((_, slot)) = instance
                .fields
                .iter_mut()
                .find(|(candidate, _)| candidate == name)
            {
                *slot = value;
            } else {
                instance.fields.push((name.to_string(), value));
            }
        });
        Ok(())
    }

    fn integer(&self, value: Value) -> Result<i64, RuntimeError> {
        match value {
            Value::Int(value) => Ok(value),
            _ => Err(self.type_error("index must be an integer")),
        }
    }

    fn truthy(&self, value: Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(value) => value,
            Value::Int(value) => value != 0,
            Value::Float(value) => value != 0.0,
            Value::Obj(id) => match self.heap.get(id) {
                Object::Str(value) => !value.is_empty(),
                Object::List(items) => !items.is_empty(),
                Object::Dict(entries) | Object::Set(entries) => !entries.is_empty(),
                Object::Function(_) => true,
                Object::Closure(_) => true,
                Object::Cell(_) => true,
                Object::Class(_)
                | Object::Instance(_)
                | Object::BoundMethod(_)
                | Object::UnboundMethod(_)
                | Object::Future(_)
                | Object::Native(_) => true,
                Object::Decimal(value) => value.minor != 0,
            },
        }
    }

    fn format_value(&self, value: Value, depth: usize) -> String {
        self.format_value_nested(value, depth, false)
    }

    fn format_value_nested(&self, value: Value, depth: usize, nested: bool) -> String {
        if depth > 16 {
            return "...".into();
        }
        match value {
            Value::Null => "null".into(),
            Value::Bool(true) => "true".into(),
            Value::Bool(false) => "false".into(),
            Value::Int(value) => value.to_string(),
            Value::Float(value) => format_float(value),
            Value::Obj(id) => match self.heap.get(id) {
                Object::Str(value) => {
                    if nested {
                        quote_text(value)
                    } else {
                        value.clone()
                    }
                }
                Object::List(items) => {
                    let inner: Vec<String> = items
                        .iter()
                        .map(|item| self.format_value_nested(*item, depth + 1, true))
                        .collect();
                    format!("[{}]", inner.join(", "))
                }
                Object::Dict(entries) => {
                    let inner: Vec<String> = entries
                        .iter()
                        .map(|(key, value)| {
                            format!(
                                "{}: {}",
                                self.format_value_nested(*key, depth + 1, true),
                                self.format_value_nested(*value, depth + 1, true)
                            )
                        })
                        .collect();
                    format!("{{{}}}", inner.join(", "))
                }
                Object::Set(entries) => {
                    let inner: Vec<String> = entries
                        .iter()
                        .map(|(key, _)| self.format_value_nested(*key, depth + 1, true))
                        .collect();
                    format!("{{{}}}", inner.join(", "))
                }
                Object::Function(_) => "<function>".into(),
                Object::Closure(_) => "<function>".into(),
                Object::Cell(_) => "<cell>".into(),
                Object::Class(class) => format!("<class {}>", class.name),
                Object::Instance(instance) => {
                    format!("<{} instance>", self.class_name(instance.class))
                }
                Object::BoundMethod(_) => "<bound method>".into(),
                Object::UnboundMethod(_) => "<unbound method>".into(),
                Object::Future(_) => "<future>".into(),
                Object::Native(native) => match native.downcast_ref::<Tensor>() {
                    Some(tensor) => tensor.to_string(),
                    None => format!("<native {}>", native.kind()),
                },
                Object::Decimal(value) => value.format(),
            },
        }
    }

    fn collect_gc(&mut self) {
        let mut roots = self.stack.clone();
        roots.extend(self.globals.iter().flatten().copied());
        roots.extend(self.exception.iter().copied());
        roots.extend(self.exit_hooks.iter().copied());
        if let Some(future) = self.active_future {
            roots.push(Value::Obj(future));
        }
        for frame in &self.frames {
            roots.extend(frame.locals.iter().copied());
        }
        for task in &self.tasks {
            if task.done {
                continue;
            }
            roots.extend(task.stack.iter().copied());
            roots.extend(task.exception.iter().copied());
            if let Some(future) = task.future {
                roots.push(Value::Obj(future));
            }
            if let Some(waiting) = task.waiting_on {
                roots.push(Value::Obj(waiting));
            }
            for frame in &task.frames {
                roots.extend(frame.locals.iter().copied());
            }
        }
        for (id, payload) in &self.unobserved {
            roots.push(Value::Obj(*id));
            roots.push(*payload);
        }
        for id in self.future_waiters.keys() {
            roots.push(Value::Obj(*id));
        }
        self.heap.collect(&roots);
        self.allocations = 0;
    }

    fn current_location(&self) -> (u32, u32) {
        let Some(frame) = self.frames.last() else {
            return (0, 1);
        };
        let ip = frame.ip.saturating_sub(1);
        self.module
            .functions
            .get(frame.function as usize)
            .and_then(|proto| proto.lines.get(ip).copied())
            .map(cortex_bytecode::module::unpack_location)
            .unwrap_or((0, 1))
    }

    fn current_line(&self) -> u32 {
        self.current_location().0
    }

    fn current_column(&self) -> u32 {
        self.current_location().1
    }

    fn trace(&self) -> Vec<String> {
        let names: Vec<String> = self
            .frames
            .iter()
            .map(|frame| {
                self.module
                    .functions
                    .get(frame.function as usize)
                    .map(|proto| proto.name.clone())
                    .unwrap_or_else(|| "?".into())
            })
            .collect();
        if names.len() <= MAX_TRACE_FRAMES {
            return names;
        }
        let keep = MAX_TRACE_FRAMES / 2;
        let mut trace = Vec::with_capacity(MAX_TRACE_FRAMES + 1);
        trace.extend(names[..keep].iter().cloned());
        trace.push(format!(
            "... {} frames omitted ...",
            names.len() - MAX_TRACE_FRAMES
        ));
        trace.extend(names[names.len() - keep..].iter().cloned());
        trace
    }

    fn error(
        &self,
        code: &'static str,
        message_en: impl Into<String>,
        message_ar: impl Into<String>,
    ) -> RuntimeError {
        RuntimeError {
            code,
            message_en: message_en.into(),
            message_ar: message_ar.into(),
            line: self.current_line(),
            column: self.current_column(),
            stack: self.trace(),
            payload: None,
        }
    }

    fn overflow(&self) -> RuntimeError {
        self.error("CTX301", "integer overflow", "تجاوز سعة العدد الصحيح")
    }

    fn type_error(&self, message: &str) -> RuntimeError {
        self.error("CTX302", message, "خطأ في نوع القيمة")
    }

    fn index_error(&self) -> RuntimeError {
        self.error("CTX304", "index out of range", "الفهرس خارج النطاق")
    }
}

fn format_float(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".into()
        } else {
            "inf".into()
        };
    }
    let text = value.to_string();
    if text.contains(['.', 'e', 'E']) {
        text
    } else {
        format!("{text}.0")
    }
}

fn quote_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn compare_ordering(ordering: std::cmp::Ordering, op: Op) -> bool {
    match op {
        Op::Lt => ordering.is_lt(),
        Op::Le => ordering.is_le(),
        Op::Gt => ordering.is_gt(),
        Op::Ge => ordering.is_ge(),
        _ => unreachable!(),
    }
}

fn normalize_index(index: i64, len: usize) -> usize {
    let index = if index < 0 { len as i64 + index } else { index };
    if index < 0 || index as usize >= len {
        usize::MAX
    } else {
        index as usize
    }
}

fn native_len(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let Some(value) = args.first() else {
        return Err(vm.error(
            "CTX302",
            "len expects one argument",
            "len تتوقع وسيطًا واحدًا",
        ));
    };
    match value {
        Value::Obj(id) => match vm.heap.get(*id) {
            Object::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
            Object::List(items) => Ok(Value::Int(items.len() as i64)),
            Object::Dict(entries) | Object::Set(entries) => Ok(Value::Int(entries.len() as i64)),
            _ => Err(vm.type_error("len expects a string, list or dict")),
        },
        _ => Err(vm.type_error("len expects a string, list or dict")),
    }
}

fn operator_method(op: Op) -> Option<&'static str> {
    Some(match op {
        Op::Add => "__add__",
        Op::Sub => "__sub__",
        Op::Mul => "__mul__",
        Op::Div => "__div__",
        Op::FloorDiv => "__floordiv__",
        Op::Mod => "__mod__",
        Op::Pow => "__pow__",
        Op::BitAnd => "__and__",
        Op::BitOr => "__or__",
        Op::BitXor => "__xor__",
        Op::Shl => "__lshift__",
        Op::Shr => "__rshift__",
        Op::Eq => "__eq__",
        Op::Ne => "__ne__",
        Op::Lt => "__lt__",
        Op::Le => "__le__",
        Op::Gt => "__gt__",
        Op::Ge => "__ge__",
        _ => return None,
    })
}

fn operator_reflected(op: Op) -> Option<&'static str> {
    Some(match op {
        Op::Add => "__radd__",
        Op::Sub => "__rsub__",
        Op::Mul => "__rmul__",
        Op::Div => "__rdiv__",
        Op::FloorDiv => "__rfloordiv__",
        Op::Mod => "__rmod__",
        Op::Pow => "__rpow__",
        Op::BitAnd => "__rand__",
        Op::BitOr => "__ror__",
        Op::BitXor => "__rxor__",
        Op::Shl => "__rlshift__",
        Op::Shr => "__rrshift__",
        Op::Lt => "__gt__",
        Op::Le => "__ge__",
        Op::Gt => "__lt__",
        Op::Ge => "__le__",
        _ => return None,
    })
}

#[cfg(test)]
mod host_tests {
    use super::{FileStat, Host};
    use std::fs;
    use tempfile::TempDir;

    struct NullHost;
    impl Host for NullHost {
        fn write(&mut self, _text: &str) {}
        fn read_line(&mut self, _prompt: &str) -> Option<String> {
            None
        }
    }

    #[test]
    fn read_dir_sorts_entries_and_keeps_hidden_files() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("b.txt"), "b").unwrap();
        fs::write(dir.path().join("a.txt"), "a").unwrap();
        fs::write(dir.path().join(".hidden"), "h").unwrap();
        let names = NullHost.read_dir(dir.path().to_str().unwrap()).unwrap();
        assert_eq!(names, vec![".hidden", "a.txt", "b.txt"]);
    }

    #[test]
    fn stat_reports_kind_size_and_mtime() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "hello").unwrap();
        let info: FileStat = NullHost.stat(file.to_str().unwrap()).unwrap();
        assert_eq!(info.kind, "file");
        assert_eq!(info.size, 5);
        assert!(info.mtime > 0);
        assert_eq!(
            NullHost.stat(dir.path().to_str().unwrap()).unwrap().kind,
            "dir"
        );
    }

    #[cfg(unix)]
    #[test]
    fn stat_reports_symlink_kind() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("target.txt");
        fs::write(&target, "x").unwrap();
        let link = dir.path().join("link.txt");
        symlink(&target, &link).unwrap();
        assert_eq!(
            NullHost.stat(link.to_str().unwrap()).unwrap().kind,
            "symlink"
        );
    }
}
