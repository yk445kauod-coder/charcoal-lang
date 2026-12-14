use assert_cmd::Command;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/ascii_logo")
}

fn app() -> PathBuf {
    root().join("main.coal")
}

fn logo(ext: &str) -> String {
    root()
        .join(format!("logo.{ext}"))
        .to_str()
        .unwrap()
        .to_string()
}

fn render(args: &[&str]) -> String {
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.arg("run").arg(app()).arg("--").args(args);
    let output = cmd.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("utf8")
}

fn braille_char(c: char) -> bool {
    ('\u{2800}'..='\u{28ff}').contains(&c)
}

#[test]
fn renders_ascii_with_requested_width_and_aspect() {
    let png = logo("png");
    let text = render(&[&png, "--width", "40"]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 20, "rows = width * 0.5");
    assert!(lines.iter().all(|line| line.chars().count() == 40));
    assert!(text.chars().any(|c| "@%#*+=-:.".contains(c)));

    let tall = render(&[&png, "--width", "40", "--aspect", "1.0"]);
    assert_eq!(tall.lines().count(), 40, "aspect 1.0 doubles the rows");
}

#[test]
fn renders_unicode_blocks() {
    let png = logo("png");
    let text = render(&[&png, "--blocks", "--width", "40"]);
    assert!(
        text.chars()
            .any(|c| c == '\u{2588}' || c == '\u{2593}' || c == '\u{2591}')
    );
}

#[test]
fn renders_braille_at_multiple_widths() {
    let png = logo("png");
    for width in ["32", "160", "240"] {
        let text = render(&[&png, "--braille", "--width", width]);
        let lines: Vec<&str> = text.lines().collect();
        let expected: usize = width.parse().unwrap();
        assert_eq!(lines.len(), expected / 2, "braille rows for width {width}");
        assert!(
            lines.iter().all(|line| line.chars().count() == expected),
            "every braille line is {width} cells"
        );
        assert!(text.chars().any(braille_char), "braille output for {width}");
        assert!(
            !text.contains('\u{2800}'),
            "blank cells are spaces, not U+2800"
        );
    }
}

#[test]
fn custom_character_ramp() {
    let png = logo("png");
    let text = render(&[&png, "--chars", " .", "--width", "30"]);
    assert!(text.chars().all(|c| c == ' ' || c == '.' || c == '\n'));
    assert!(text.contains('.'), "dark pixels use the second ramp char");
}

#[test]
fn invert_flips_light_and_dark_backgrounds() {
    let png = logo("png");
    let normal = render(&[&png, "--width", "40"]);
    let inverted = render(&[&png, "--width", "40", "--invert"]);
    assert_ne!(normal, inverted);
    // logo.png is transparent -> composited over white, so the top row is light.
    assert!(normal.lines().next().unwrap().contains('@'));
    assert!(inverted.lines().next().unwrap().chars().all(|c| c == ' '));
}

#[test]
fn jpg_input_and_dark_background_invert() {
    let jpg = logo("jpg");
    let normal = render(&[&jpg, "--width", "40"]);
    assert!(normal.lines().next().unwrap().chars().all(|c| c == ' '));
    let inverted = render(&[&jpg, "--width", "40", "--invert"]);
    assert!(inverted.lines().next().unwrap().contains('@'));
}

#[test]
fn writes_output_file_with_slogan() {
    let png = logo("png");
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("logo.txt");
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.arg("run")
        .arg(app())
        .arg("--")
        .args([&png, "--width", "30", "--slogan", "شاركوال", "--out"])
        .arg(&out);
    cmd.assert()
        .success()
        .stdout(predicates::str::contains("wrote"));
    let written = std::fs::read_to_string(&out).unwrap();
    assert!(written.contains("شاركوال"));
    assert_eq!(written.lines().count(), 16, "15 rows + slogan");
}

#[test]
fn reports_user_errors_with_status_two() {
    let mut unknown = Command::cargo_bin("charcoal").unwrap();
    unknown.arg("run").arg(app()).arg("--").arg("--bogus");
    unknown
        .assert()
        .code(2)
        .stdout(predicates::str::contains("unknown option"));

    let mut missing = Command::cargo_bin("charcoal").unwrap();
    missing.arg("run").arg(app()).arg("--");
    missing
        .assert()
        .code(2)
        .stdout(predicates::str::contains("no input image"));
}

#[test]
fn help_and_version_exit_zero() {
    let mut version = Command::cargo_bin("charcoal").unwrap();
    version.arg("run").arg(app()).arg("--").arg("--version");
    version
        .assert()
        .success()
        .stdout(predicates::str::contains("ASCII-LOGO 1.2.0"));

    let mut help = Command::cargo_bin("charcoal").unwrap();
    help.arg("run").arg(app()).arg("--").arg("--help");
    help.assert()
        .success()
        .stdout(predicates::str::contains("--braille"));
}
