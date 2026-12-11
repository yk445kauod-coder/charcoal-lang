use charcoal_conformance::run_cases;

#[test]
fn runs_the_seed_cases() {
    let results = run_cases(std::path::Path::new("../../tests/conformance/cases"));
    assert!(!results.is_empty());
    assert!(results.iter().all(|r| r.passed), "{results:#?}");
}
