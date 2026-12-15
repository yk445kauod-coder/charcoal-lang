use cortex_runtime::run_source;

#[test]
fn unknown_name_is_cortex003() {
    let err = run_source("show missing\n", "t").unwrap_err();
    assert_eq!(err[0].code, "CTX003");
}

#[test]
fn type_mismatch_is_cortex302() {
    let err = run_source("show 1 + \"x\"\n", "t").unwrap_err();
    assert_eq!(err[0].code, "CTX302");
}

#[test]
fn diagnostic_has_both_languages() {
    let err = run_source("show missing\n", "t").unwrap_err();
    assert!(!err[0].message_en.is_empty());
    assert!(!err[0].message_ar.is_empty());
}
