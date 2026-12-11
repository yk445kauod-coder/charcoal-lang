fn main() {
    if let Some(code) = charcoal_cli::bundle::run_bundle_if_present() {
        std::process::exit(code);
    }
    std::process::exit(charcoal_cli::run_cli());
}
