fn main() {
    cortex_cli::install_broken_pipe_hook();
    cortex_cli::install_interrupt_handler();
    if let Some(code) = cortex_cli::bundle::run_bundle_if_present() {
        std::process::exit(code);
    }
    // Windows gives the main thread 1 MiB; the AI training graph needs more.
    let code = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(cortex_cli::run_cli)
        .map(|handle| handle.join().unwrap_or(1))
        .unwrap_or_else(|error| {
            eprintln!("cortex: cannot start CLI worker: {error}");
            1
        });
    std::process::exit(code);
}
