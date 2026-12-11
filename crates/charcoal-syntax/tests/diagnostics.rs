use charcoal_syntax::{Diagnostic, Severity, SourceMap, Span};

#[test]
fn line_col_is_one_based() {
    let mut map = SourceMap::new();
    let id = map.add("a.coal", "show 1\nshow 2\n");
    let span = Span {
        source: id,
        start: 9,
        end: 13,
    };
    assert_eq!(map.line_col(span), (2, 3));
}

#[test]
fn diagnostic_serializes_bilingual_fields() {
    let d = Diagnostic {
        code: "CHC001",
        severity: Severity::Error,
        message_en: "bad token".into(),
        message_ar: "رمز غير صالح".into(),
        span: Span {
            source: 0,
            start: 0,
            end: 1,
        },
        line: None,
        hint: None,
    };
    let json = serde_json::to_string(&d).unwrap();
    assert!(json.contains("message_en"));
    assert!(json.contains("message_ar"));
    assert!(json.contains("CHC001"));
}
