use cortex_runtime::{RunOptions, run_source, run_source_stdin_with};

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

#[test]
fn stdin_runs_map_errors_to_the_call_column() {
    let failure =
        run_source_stdin_with("show int(\"abc\")\n", "main.cortex", RunOptions::default())
            .unwrap_err();
    let diagnostic = &failure.diagnostics[0];
    assert_eq!(diagnostic.line, Some(1));
    assert_eq!(diagnostic.span.start, 5);
    assert!(diagnostic.message_en.contains("\"abc\""));
}

#[test]
fn invalid_comparisons_name_both_operands() {
    let failure = run_source_stdin_with("show [1] < [2]\n", "main.cortex", RunOptions::default())
        .unwrap_err();
    let message = &failure.diagnostics[0].message_en;
    assert!(message.contains("list"));
    assert!(message.contains("[1] < [2]"));
}

#[test]
fn undefined_name_span_covers_only_the_identifier() {
    let cases = [
        ("show 1 + nope\n", 9, 13),
        ("foo(1)\n", 0, 3),
        ("show \"a\"\nshow \"b\"\nshow undefined_name\n", 23, 37),
    ];
    for (source, start, end) in cases {
        let err = run_source(source, "t").unwrap_err();
        let diagnostic = err
            .iter()
            .find(|diagnostic| diagnostic.code == "CTX003")
            .expect("undefined name");
        assert_eq!(
            (diagnostic.span.start, diagnostic.span.end),
            (start, end),
            "{source:?}"
        );
    }
}
