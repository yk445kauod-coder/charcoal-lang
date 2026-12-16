use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crate is under crates/")
        .to_path_buf()
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().and_then(|value| value.to_str()) == Some("cortex") {
            out.push(path);
        }
    }
}

fn corpus() -> Vec<PathBuf> {
    let root = repo_root();
    let mut files = Vec::new();
    collect(&root.join("tests/conformance/cases"), &mut files);
    collect(&root.join("examples"), &mut files);
    collect(&root.join("packages"), &mut files);
    files.sort();
    files
}

#[test]
fn ast_matches_legacy_on_corpus() {
    let files = corpus();
    assert!(
        files.len() >= 100,
        "corpus is unexpectedly small: {}",
        files.len()
    );
    let mut checked = 0;
    let mut failures = Vec::new();
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let lexed = cortex_syntax::lex(&text, 0);
        let legacy = cortex_syntax::parse(lexed.tokens, 0);
        let v2 = cortex_syntax_v2::parse(&text, 0);
        if !legacy.diagnostics.is_empty() {
            continue;
        }
        checked += 1;
        if legacy.program != v2.ast {
            failures.push(format!("{}: AST differs", path.display()));
        }
        if !v2.diagnostics.is_empty() {
            failures.push(format!(
                "{}: v2 diagnostics on valid input: {:?}",
                path.display(),
                v2.diagnostics
            ));
        }
    }
    assert!(
        checked >= 100,
        "only {checked} valid corpus files were checked"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn diagnostics_match_legacy_on_corpus() {
    let mut failures = Vec::new();
    for path in corpus() {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let lexed = cortex_syntax::lex(&text, 0);
        let mut expected = lexed.diagnostics.clone();
        let legacy = cortex_syntax::parse(lexed.tokens, 0);
        expected.extend(legacy.diagnostics);
        let v2 = cortex_syntax_v2::parse(&text, 0);
        if expected != v2.diagnostics {
            failures.push(format!(
                "{}: expected {:?}, got {:?}",
                path.display(),
                expected,
                v2.diagnostics
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn lossless_text_round_trips() {
    for path in corpus() {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let parsed = cortex_syntax_v2::parse(&text, 0);
        let node = cortex_syntax_v2::SyntaxNode::new_root(parsed.green);
        assert_eq!(node.to_string(), text, "{}", path.display());
    }
}

#[test]
fn tree_has_statement_expression_and_block_nodes() {
    let source = "if true {\n  show 1 + 2\n}\n";
    let parsed = cortex_syntax_v2::parse(source, 0);
    let node = cortex_syntax_v2::SyntaxNode::new_root(parsed.green);
    let kinds: Vec<_> = node.descendants().map(|child| child.kind()).collect();
    assert!(kinds.contains(&cortex_syntax_v2::SyntaxKind::Statement));
    assert!(kinds.contains(&cortex_syntax_v2::SyntaxKind::Expression));
    assert!(kinds.contains(&cortex_syntax_v2::SyntaxKind::Block));
}

#[test]
fn edge_cases_are_lossless() {
    for source in [
        "",
        "   \n",
        "# only a comment\n",
        "\u{FEFF}show 1\n",
        "show \"عربي\"\r\nshow \"🙂\"\n",
        "set x to 1 # trailing\n",
    ] {
        let parsed = cortex_syntax_v2::parse(source, 0);
        let node = cortex_syntax_v2::SyntaxNode::new_root(parsed.green);
        assert_eq!(node.to_string(), source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    }
}
