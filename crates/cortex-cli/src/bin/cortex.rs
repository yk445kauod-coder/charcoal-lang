fn main() {
    cortex_cli::install_broken_pipe_hook();
    if let Some(code) = cortex_cli::bundle::run_bundle_if_present() {
        std::process::exit(code);
    }
    std::process::exit(cortex_cli::run_cli());
}
