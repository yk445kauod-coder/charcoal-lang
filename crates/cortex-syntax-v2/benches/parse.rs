use criterion::{Criterion, criterion_group, criterion_main};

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

criterion_group!(benches, bench_parse);
criterion_main!(benches);
