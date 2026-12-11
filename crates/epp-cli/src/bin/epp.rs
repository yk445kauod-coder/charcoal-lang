fn main() {
    if let Some(code) = epp_cli::bundle::run_bundle_if_present() {
        std::process::exit(code);
    }
    std::process::exit(epp_cli::run_cli());
}
