//! Interactive breakpoint debugger for the stack VM.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Instant;

use cortex_engine::{ExpandedSource, Project};
use cortex_runtime::{RunOptions, compile_source, new_vm};
use cortex_vm::{Host, Vm};

struct ConsoleHost;

impl Host for ConsoleHost {
    fn write(&mut self, text: &str) {
        print!("{text}");
        let _ = io::stdout().flush();
    }

    fn read_line(&mut self, prompt: &str) -> Option<String> {
        if !prompt.is_empty() {
            print!("{prompt}");
            let _ = io::stdout().flush();
        }
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_string()),
        }
    }
}

pub(crate) enum LineMap {
    Identity {
        file: String,
        source: String,
    },
    Project {
        expanded: ExpandedSource,
        root: PathBuf,
    },
}

impl LineMap {
    pub(crate) fn locate(&self, line: u32) -> (String, u32) {
        match self {
            Self::Identity { file, .. } => (file.clone(), line),
            Self::Project { expanded, .. } => expanded.map_line(line),
        }
    }

    pub(crate) fn text(&self, file: &str, line: u32) -> String {
        let source = match self {
            Self::Identity {
                file: identity,
                source,
            } if identity == file => Some(source.clone()),
            Self::Project { root, .. } => fs::read_to_string(root.join(file)).ok(),
            Self::Identity { .. } => None,
        };
        source
            .and_then(|source| {
                source
                    .lines()
                    .nth(line.saturating_sub(1) as usize)
                    .map(str::to_string)
            })
            .unwrap_or_default()
    }
}

pub fn run(path: Option<PathBuf>, breakpoints: Vec<u32>) -> i32 {
    let path = match crate::resolve_source(path) {
        Ok(path) => path,
        Err(code) => return code,
    };
    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("cortex: {}: {error}", path.display());
            return 1;
        }
    };
    let name = path.display().to_string();
    let (code, map, entry_file) = match Project::open(&path) {
        Ok(project) => {
            let label = project.relative(&path).display().to_string();
            match project.expand_source(&source, &label) {
                Ok(expanded) => {
                    let code = expanded.source.clone();
                    (
                        code,
                        LineMap::Project {
                            expanded,
                            root: project.root().to_path_buf(),
                        },
                        label,
                    )
                }
                Err(error) => {
                    eprintln!("cortex: {error}");
                    return 1;
                }
            }
        }
        Err(_) => (
            source.clone(),
            LineMap::Identity {
                file: name.clone(),
                source,
            },
            name.clone(),
        ),
    };
    let module = match compile_source(&code, &name) {
        Ok(module) => module,
        Err(diagnostics) => {
            crate::diagnostics::print(&diagnostics, Some(&code), &name);
            return 1;
        }
    };
    let mut vm = new_vm(module, Box::new(ConsoleHost));
    let limits = RunOptions::from_env();
    vm.set_memory_limit(limits.max_heap_bytes);
    vm.set_deadline(limits.timeout.map(|timeout| Instant::now() + timeout));
    let mut breaks: BTreeSet<u32> = breakpoints.into_iter().filter(|line| *line > 0).collect();
    if breaks.is_empty() {
        println!("debug: no breakpoints; stepping from the first line");
    } else {
        let list: Vec<String> = breaks.iter().map(u32::to_string).collect();
        println!("debug: breakpoints at line {}", list.join(", "));
    }
    println!("debug: commands are c (continue), n (next), bt, l, g, p NAME, b LINE, h, q");
    let mut stepping = true;
    let mut last_line = None;
    let hook = Box::new(move |vm: &mut Vm, _function: u32, line: u32| {
        let (file, mapped_line) = map.locate(line);
        if mapped_line == 0 {
            last_line = Some(mapped_line);
            return true;
        }
        let same_line = last_line == Some(mapped_line);
        let break_here = file == entry_file && breaks.contains(&mapped_line);
        if !(stepping && !same_line) && !(break_here && !same_line) {
            last_line = Some(mapped_line);
            return true;
        }
        stepping = false;
        last_line = Some(mapped_line);
        println!();
        println!("-- {file}:{mapped_line} --");
        let text = map.text(&file, mapped_line);
        if !text.trim().is_empty() {
            println!("{}", text.trim_end());
        }
        print_state(vm);
        loop {
            print!("(cortex-debug) ");
            let _ = io::stdout().flush();
            let mut command = String::new();
            if io::stdin().read_line(&mut command).unwrap_or(0) == 0 {
                return false;
            }
            let command = command.trim();
            match command {
                "" | "c" | "continue" => return true,
                "n" | "next" | "s" | "step" => {
                    stepping = true;
                    return true;
                }
                "q" | "quit" | "exit" => return false,
                "bt" | "backtrace" => {
                    for (index, frame) in vm.backtrace().iter().rev().enumerate() {
                        println!("#{index} {frame}");
                    }
                }
                "l" | "locals" => print_locals(vm),
                "g" | "globals" => print_globals(vm),
                "builtins" | "bi" => print_builtins(vm),
                "h" | "help" => {
                    println!("c continue, n next, bt backtrace, l locals, g globals");
                    println!("builtins list every builtin, p NAME print a global");
                    println!("b LINE add a breakpoint, q quit");
                }
                command if command.starts_with("p ") => {
                    let name = command[2..].trim();
                    match vm
                        .globals_snapshot()
                        .into_iter()
                        .find(|(global, _)| global == name)
                    {
                        Some((_, value)) => println!("{name} = {value}"),
                        None => println!("unknown global: {name}"),
                    }
                }
                command if command.starts_with("b ") => match command[2..].trim().parse() {
                    Ok(line) if line > 0 => {
                        breaks.insert(line);
                        println!("breakpoint at line {line}");
                    }
                    _ => println!("usage: b LINE"),
                },
                other => println!("unknown command: {other}"),
            }
        }
    });
    vm.set_debug_hook(hook);
    match vm.run() {
        Ok(_) => 0,
        Err(error) if error.code == "CTX303" => 0,
        Err(error) => {
            eprintln!("{}: {} (line {})", error.code, error.message_en, error.line);
            1
        }
    }
}

fn print_state(vm: &Vm) {
    print_globals(vm);
    print_locals(vm);
    let stack = vm.stack_snapshot();
    if !stack.is_empty() {
        println!("stack: {}", stack.join(", "));
    }
}

fn print_globals(vm: &Vm) {
    let (builtins, user): (Vec<_>, Vec<_>) = vm
        .globals_values_snapshot()
        .into_iter()
        .partition(|(name, _)| vm.is_native_name(name));
    if user.is_empty() {
        println!(
            "globals: no user globals yet ({} builtins hidden; use `builtins` to list them)",
            builtins.len()
        );
        return;
    }
    let values: Vec<String> = user
        .into_iter()
        .map(|(name, value)| format!("{name} = {}", vm.value_to_string(value)))
        .collect();
    println!("globals: {}", values.join(", "));
}

fn print_builtins(vm: &Vm) {
    let mut names: Vec<String> = vm
        .globals_values_snapshot()
        .into_iter()
        .filter(|(name, _)| vm.is_native_name(name))
        .map(|(name, _)| name)
        .collect();
    names.sort();
    println!("builtins ({}): {}", names.len(), names.join(", "));
}

fn print_locals(vm: &Vm) {
    let locals = vm.locals_snapshot();
    if !locals.is_empty() {
        let values: Vec<String> = locals
            .into_iter()
            .map(|(index, value)| format!("#{index} = {value}"))
            .collect();
        println!("locals: {}", values.join(", "));
    }
}
