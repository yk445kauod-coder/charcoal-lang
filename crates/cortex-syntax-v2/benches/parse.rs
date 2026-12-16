use cortex_syntax_v2::{SourceText, SyntaxDb, parse_tracked};
use criterion::{Criterion, criterion_group, criterion_main};
use salsa::Setter;

const UNIT: &str = include_str!("../../../examples/hello.cortex");

fn source() -> String {
    UNIT.repeat(400)
}

fn bench_parse(c: &mut Criterion) {
    let source = source();
    c.bench_function("legacy_parse", |b| {
        b.iter(|| {
            let lexed = cortex_syntax::lex(&source, 0);
            cortex_syntax::parse(lexed.tokens, 0)
        });
    });
    c.bench_function("syntax_v2_parse", |b| {
        b.iter(|| cortex_syntax_v2::parse(&source, 0));
    });
}

fn bench_incremental(c: &mut Criterion) {
    let base = UNIT.repeat(20);
    let edited = base.replacen("show", "show ", 1);
    let mut db = SyntaxDb::default();
    let input = SourceText::new(&db, 0, base);
    let _ = parse_tracked(&db, input).clone();
    c.bench_function("tracked_reparse_one_edit", |b| {
        b.iter(|| {
            input.set_text(&mut db).to(edited.clone());
            parse_tracked(&db, input).clone()
        });
    });
}

criterion_group!(benches, bench_parse, bench_incremental);
criterion_main!(benches);
