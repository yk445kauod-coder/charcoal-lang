use charcoal_conformance::load_cases;

#[test]
fn loads_a_case_directory() {
    let dir = tempfile::tempdir().unwrap();
    let case = dir.path().join("hello");
    std::fs::create_dir(&case).unwrap();
    std::fs::write(case.join("main.coal"), "show 1\n").unwrap();
    std::fs::write(case.join("stdout.txt"), "1\n").unwrap();
    std::fs::write(case.join("stderr.txt"), "").unwrap();
    std::fs::write(case.join("exit.txt"), "0\n").unwrap();
    let cases = load_cases(dir.path()).unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].name, "hello");
    assert_eq!(cases[0].exit_code, 0);
}
