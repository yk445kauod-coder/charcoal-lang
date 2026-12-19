use std::path::PathBuf;

use cortex_editor::view::{DiagnosticMark, DrawOp, Severity};
use cortex_editor::{Buffer, Cursor, CursorSet, EditorView, Highlighter, Theme};
use image::RgbaImage;

fn scenario(name: &str) -> (Buffer, CursorSet, EditorView) {
    let mut view = EditorView {
        width: 480,
        height: 180,
        ..EditorView::default()
    };
    let (text, cursors) = match name {
        "plain" => (
            "show \"hello\"\nset x to 42\nif x > 1 {\n  show x\n}\n",
            CursorSet::new(0),
        ),
        "selection" => ("let name = \"Cortex\"\n", {
            let mut cursors = CursorSet::new(14);
            cursors.primary_mut().anchor = Some(11);
            cursors
        }),
        "multicursor" => ("alpha\nbeta\ngamma\n", {
            let mut cursors = CursorSet::new(0);
            cursors.add(Cursor::new(6));
            cursors.add(Cursor::new(11));
            cursors
        }),
        "rtl" => ("show \"مرحبا بالعالم\"\nlet س = 3\n", CursorSet::new(0)),
        "long-line" => (
            "show \"a very long line that is clipped at the right edge of the view\"\n",
            CursorSet::new(0),
        ),
        "gutter-breakpoint" => ("one\ntwo\nthree\n", CursorSet::new(4)),
        "error-squiggle" => ("show 1\nset x to\nshow x\n", CursorSet::new(8)),
        "warning-squiggle" => ("show 1\nshow 2\n", CursorSet::new(0)),
        "scrolled" => (
            "zero\none\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\n",
            CursorSet::new(30),
        ),
        "mixed-bidi" => ("abc مرحبا xyz 123\n", CursorSet::new(5)),
        "wrapped" => (
            "show \"this line is deliberately long enough to wrap several times inside the editor view\"\n",
            CursorSet::new(10),
        ),
        _ => panic!("unknown scenario"),
    };
    match name {
        "gutter-breakpoint" => view.breakpoints.push(1),
        "error-squiggle" => view.diagnostics.push(DiagnosticMark {
            line: 1,
            severity: Severity::Error,
        }),
        "warning-squiggle" => view.diagnostics.push(DiagnosticMark {
            line: 0,
            severity: Severity::Warning,
        }),
        "scrolled" => view.scroll_line = 5,
        "wrapped" => view.wrap = true,
        _ => {}
    }
    (Buffer::from_text(text), cursors, view)
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.png"))
}

fn assert_close(name: &str, actual: &RgbaImage, expected: &RgbaImage) {
    assert_eq!(actual.dimensions(), expected.dimensions(), "{name} size");
    let mut bad = 0usize;
    for (left, right) in actual.pixels().zip(expected.pixels()) {
        let diff = left
            .0
            .iter()
            .zip(right.0.iter())
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        if diff > 2 {
            bad += 1;
        }
    }
    let ratio = bad as f64 / (actual.width() * actual.height()) as f64;
    assert!(ratio < 0.005, "{name}: {ratio:.3} of pixels differ");
}

#[test]
fn golden_frames_match() {
    let update = std::env::var("UPDATE_GOLDEN").is_ok();
    for name in [
        "plain",
        "selection",
        "multicursor",
        "rtl",
        "long-line",
        "gutter-breakpoint",
        "error-squiggle",
        "warning-squiggle",
        "scrolled",
        "mixed-bidi",
        "wrapped",
    ] {
        let (buffer, cursors, view) = scenario(name);
        let mut highlighter = Highlighter::new();
        let frame = view.frame(&buffer, &cursors, &mut highlighter, Theme::default());
        let (width, height, pixels) = frame.render().expect("render");
        let actual = RgbaImage::from_raw(width, height, pixels).expect("rgba");
        let path = golden_path(name);
        if update || !path.exists() {
            actual.save(&path).expect("save golden");
        }
        let expected = image::open(&path).expect("open golden").to_rgba8();
        assert_close(name, &actual, &expected);
    }
}

#[test]
fn arabic_identifier_keeps_logical_column_order() {
    let (buffer, cursors, view) = scenario("rtl");
    let mut highlighter = Highlighter::new();
    let frame = view.frame(&buffer, &cursors, &mut highlighter, Theme::default());
    let texts: Vec<(i32, String)> = frame
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { x, y, text, .. } if *y == 25 => Some((*x, text.clone())),
            _ => None,
        })
        .collect();
    let x_of = |needle: &str| {
        texts
            .iter()
            .find(|(_, text)| text == needle)
            .map(|(x, _)| *x)
            .unwrap_or_else(|| panic!("missing {needle:?} in {texts:?}"))
    };
    assert!(x_of("let") < x_of("س"));
    assert!(x_of("س") < x_of("="));
    assert!(x_of("=") < x_of("3"));
}
