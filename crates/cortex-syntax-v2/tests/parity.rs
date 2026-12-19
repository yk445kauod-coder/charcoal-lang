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

#[test]
fn logos_lexer_matches_legacy_on_corpus() {
    let mut failures = Vec::new();
    for path in corpus() {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let expected = cortex_syntax::lex(&text, 0);
        let actual = cortex_syntax_v2::lexer::lex(&text, 0);
        if expected.tokens != actual.tokens {
            failures.push(format!("{}: tokens differ", path.display()));
        }
        if expected.diagnostics != actual.diagnostics {
            failures.push(format!(
                "{}: diagnostics differ: expected {:?}, got {:?}",
                path.display(),
                expected.diagnostics,
                actual.diagnostics
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn logos_lexer_matches_legacy_on_edge_cases() {
    for source in [
        "",
        "   \n",
        "# comment\n",
        "\u{FEFF}show 1\n",
        "show 0x\n",
        "show 0x1G\n",
        "show 0b102\n",
        "show 1e\n",
        "show 1e+\n",
        "show 1__2\n",
        "show \"abc\n",
        "show @\n",
        "if true {\n\tshow 1\n        show 2\n}\n",
        "show \"عربي\"\r\nshow \"🙂\"\n",
        "show \"\"\"a\nb\"\"\"\n",
        "show 1 +\n  2\n",
    ] {
        let expected = cortex_syntax::lex(source, 0);
        let actual = cortex_syntax_v2::lexer::lex(source, 0);
        assert_eq!(expected.tokens, actual.tokens, "tokens for {source:?}");
        assert_eq!(
            expected.diagnostics, actual.diagnostics,
            "diagnostics for {source:?}"
        );
    }
}

#[test]
fn typed_tree_exposes_statements_blocks_and_leaf_kinds() {
    use cortex_syntax_v2::SyntaxKind;
    use std::collections::HashSet;

    let parsed = cortex_syntax_v2::parse("if true {\n  show x + 2\n}\n", 0);
    let file = parsed.source_file();
    assert_eq!(file.syntax().kind(), SyntaxKind::SourceFile);

    let statements: Vec<_> = file.statements().collect();
    assert_eq!(statements.len(), 1);
    assert!(statements[0].text().contains("if true"));

    let block = statements[0].blocks().next().expect("if block");
    assert_eq!(block.statements().count(), 1);

    let expression = statements[0]
        .expressions()
        .find(|expression| expression.text().contains("x + 2"))
        .expect("inner expression");
    let token_kinds: HashSet<_> = expression.tokens().map(|token| token.kind()).collect();
    assert!(token_kinds.contains(&SyntaxKind::Int));
    assert!(token_kinds.contains(&SyntaxKind::Punct));
    assert!(token_kinds.contains(&SyntaxKind::Whitespace));

    let file_kinds: HashSet<_> = file.tokens().map(|token| token.kind()).collect();
    assert!(file_kinds.contains(&SyntaxKind::Keyword));
    assert!(file_kinds.contains(&SyntaxKind::Ident));
}

#[test]
fn new_syntax_matches_legacy() {
    for source in [
        "func total first *rest {\n  return first\n}\n",
        "func add(a, b=2, *rest) {\n  return a + b\n}\n",
        "@wrap\nfunc f x {\n  return x\n}\n",
        "set a, b to [1, 2]\n",
        "a, b = [1, 2]\n",
        "set s to {1, 2, 2}\n",
        "set s to {x for x in [1, 2]}\n",
        "set d to {x: x * 2 for x in [1, 2]}\n",
        "set xs to [x * 2 for x in [1, 2] if x > 1]\n",
        "show 1 if true else 2\n",
        "show 6 & 3 | 1 ^ 2\n",
        "show 1 << 4\n",
        "show ~0\n",
        "show \"abc\".upper()\n",
        "show [1, 2].push(3)\n",
        "set f to lambda a b=3: a + b\n",
    ] {
        let lexed = cortex_syntax::lex(source, 0);
        let legacy = cortex_syntax::parse(lexed.tokens, 0);
        assert!(
            legacy.diagnostics.is_empty(),
            "legacy rejected {source:?}: {:?}",
            legacy.diagnostics
        );
        let v2 = cortex_syntax_v2::parse(source, 0);
        assert_eq!(legacy.program, v2.ast, "AST differs for {source:?}");
        assert!(
            v2.diagnostics.is_empty(),
            "v2 diagnostics for {source:?}: {:?}",
            v2.diagnostics
        );
    }
}
