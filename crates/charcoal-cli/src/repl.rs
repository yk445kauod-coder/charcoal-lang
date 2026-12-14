use std::io::{self, IsTerminal, Write};

use charcoal_runtime::run_source_capture;

pub fn start(plain: bool) {
    if !plain && io::stdin().is_terminal() && io::stdout().is_terminal() {
        if crate::tui::run().is_ok() {
            return;
        }
        eprintln!("charcoal: interactive UI unavailable, falling back to plain REPL");
    }
    start_plain();
}

fn print_banner() {
    println!(
        "  \u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{2588}  CharCoal {} · native REPL",
        env!("CARGO_PKG_VERSION")
    );
    println!("  \u{2588}\u{2588}      type :help for commands");
    println!("  \u{2588}\u{2588}      exit to quit");
    println!("  \u{2588}\u{2588}\u{2588}\u{2588}\u{2588}\u{2588}");
}

fn start_plain() {
    print_banner();
    let stdin = io::stdin();
    let mut buffer = String::new();
    let mut collecting = false;
    loop {
        print!("{}", if collecting { "... " } else { ">>> " });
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
        if !collecting && line.trim() == "exit" {
            break;
        }
        if collecting {
            buffer.push_str(&line);
            if line.trim().is_empty() {
                evaluate(&buffer);
                buffer.clear();
                collecting = false;
            }
            continue;
        }
        if line.trim_end().ends_with(':') {
            buffer.push_str(&line);
            collecting = true;
            continue;
        }
        evaluate(&line);
    }
    if !buffer.trim().is_empty() {
        evaluate(&buffer);
    }
}

fn evaluate(source: &str) {
    match run_source_capture(source, "<repl>") {
        Ok(result) => {
            print!("{}", result.output);
            if !matches!(result.value, charcoal_vm::Value::Null) {
                println!("{}", format_value(result.value));
            }
        }
        Err(failure) => {
            print!("{}", failure.output);
            for diagnostic in failure.diagnostics {
                eprintln!(
                    "{}: {} / {}",
                    diagnostic.code, diagnostic.message_en, diagnostic.message_ar
                );
            }
        }
    }
}

fn format_value(value: charcoal_vm::Value) -> String {
    match value {
        charcoal_vm::Value::Null => "null".into(),
        charcoal_vm::Value::Bool(value) => value.to_string(),
        charcoal_vm::Value::Int(value) => value.to_string(),
        charcoal_vm::Value::Float(value) => value.to_string(),
        charcoal_vm::Value::Obj(_) => "<object>".into(),
    }
}
