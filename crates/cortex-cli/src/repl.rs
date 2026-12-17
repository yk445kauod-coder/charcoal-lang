use std::io::{self, IsTerminal, Write};

use cortex_runtime::{ReplSession, RunFailure, RunOptions};

const HELP: &str = "\
commands:
  :help            show this help
  :load <file>     add a Cortex file to this session
  :clear           clear the screen and session state
  :quit / exit     leave the REPL
enter an expression to print its value; blocks may span lines.
";

pub fn start(plain: bool, options: RunOptions) {
    if !plain && io::stdin().is_terminal() && io::stdout().is_terminal() {
        if crate::tui::run_with_options(options.clone()).is_ok() {
            return;
        }
        eprintln!("cortex: interactive UI unavailable, falling back to plain REPL");
    }
    start_plain(options);
}

fn print_banner() {
    println!(
        "  \u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{2588}  Cortex {} · native REPL",
        env!("CARGO_PKG_VERSION")
    );
    println!("  \u{2588}\u{2588}      type :help for commands");
    println!("  \u{2588}\u{2588}      exit to quit");
    println!("  \u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{2588}");
}

fn start_plain(options: RunOptions) {
    print_banner();
    let mut session = ReplSession::with_options("<repl>", options);
    let stdin = io::stdin();
    let mut buffer = String::new();
    let mut depth = 0i64;
    loop {
        print!("{}", if depth > 0 { "... " } else { ">>> " });
        if io::stdout().flush().is_err() {
            return;
        }
        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                eprintln!("{error}");
                break;
            }
        }
        if depth == 0 {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if matches!(trimmed, "exit" | ":quit" | ":q") {
                break;
            }
            if let Some(command) = trimmed.strip_prefix(':') {
                handle_command(command, &mut session);
                continue;
            }
        }
        buffer.push_str(&line);
        depth += brace_delta(&line);
        if depth <= 0 {
            evaluate(&mut session, &buffer);
            buffer.clear();
            depth = 0;
        }
    }
    if !buffer.trim().is_empty() {
        evaluate(&mut session, &buffer);
    }
}

fn handle_command(command: &str, session: &mut ReplSession) {
    let (name, argument) = match command.split_once(char::is_whitespace) {
        Some((name, rest)) => (name, rest.trim()),
        None => (command, ""),
    };
    match name {
        "help" | "h" | "?" => print!("{HELP}"),
        "clear" => {
            session.clear();
            print!("\x1b[2J\x1b[H");
        }
        "load" if !argument.is_empty() => match std::fs::read_to_string(argument) {
            Ok(source) => evaluate(session, &source),
            Err(error) => eprintln!("cortex: cannot read {argument}: {error}"),
        },
        "load" => eprintln!("usage: :load <file>"),
        other => eprintln!("cortex: unknown command :{other} (type :help)"),
    }
}

fn evaluate(session: &mut ReplSession, source: &str) {
    match session.eval(source, "<repl>") {
        Ok(result) => {
            print!("{}", result.output);
            if let Some(value) = result.value {
                println!("{value}");
            }
        }
        Err(failure) => print_failure(failure),
    }
}

fn print_failure(failure: RunFailure) {
    print!("{}", failure.output);
    for diagnostic in failure.diagnostics {
        eprintln!(
            "{}: {} / {}",
            diagnostic.code, diagnostic.message_en, diagnostic.message_ar
        );
    }
}

fn brace_delta(line: &str) -> i64 {
    let mut delta = 0;
    let mut in_string = false;
    let mut escaped = false;
    for c in line.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '#' => break,
            '{' => delta += 1,
            '}' => delta -= 1,
            _ => {}
        }
    }
    delta
}
