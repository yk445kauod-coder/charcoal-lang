#[test]
fn workspace_builds() {
    assert_eq!(cortex_syntax::version(), env!("CARGO_PKG_VERSION"));
}
