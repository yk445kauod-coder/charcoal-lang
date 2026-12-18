//! Guards against per-parse leaks that ASan fuzzing would only surface as a
//! slow RSS climb (#53). Skipped where /proc is unavailable.

use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;

#[cfg(target_os = "linux")]
fn rss_bytes() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096)
}

#[test]
#[cfg(target_os = "linux")]
fn parsing_many_inputs_keeps_rss_flat() {
    let sources = [
        "func add a b:\n  return a + b\nshow add(1, 2)\n",
        "if x > 1 {\n  show \"big\"\n} else {\n  show \"small\"\n}\n",
        "class A:\n  func init x:\n    me.x = x\n  func get:\n    return me.x\n",
        "set items to [1, 2, 3]\nfor item in items {\n  show item\n}\n",
        "try {\n  show 1 / 0\n} catch e {\n  show e\n}\n",
    ];
    let parse_all = |count: usize| {
        for index in 0..count {
            let source = sources[index % sources.len()];
            let out = parse(lex(source, 0).tokens, 0);
            assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        }
    };

    parse_all(5_000);
    let baseline = rss_bytes().expect("RSS readable");
    parse_all(1_000_000);
    let after = rss_bytes().expect("RSS readable");
    let growth = after.saturating_sub(baseline);
    assert!(
        growth < 8 * 1024 * 1024,
        "RSS grew by {growth} bytes over 1M parses (baseline {baseline})"
    );
}
