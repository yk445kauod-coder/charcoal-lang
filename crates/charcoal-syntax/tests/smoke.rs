#[test]
fn workspace_builds() {
    assert_eq!(charcoal_syntax::version(), env!("CARGO_PKG_VERSION"));
}
