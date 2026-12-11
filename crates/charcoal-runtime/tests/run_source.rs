use charcoal_runtime::run_source;

#[test]
fn len_str_abs_and_type_work() {
    let result = run_source(
        "show len [1,2,3]\nshow str 12\nshow abs -4\nshow type 1.5\n",
        "t",
    )
    .unwrap();
    assert_eq!(result.output, "3\n12\n4\nfloat\n");
}

#[test]
fn input_without_host_input_is_null() {
    let result = run_source("input name\nshow name\n", "t").unwrap();
    assert_eq!(result.output, "null\n");
}
