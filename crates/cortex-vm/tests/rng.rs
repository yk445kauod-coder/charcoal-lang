mod support;

use cortex_bytecode::compile;
use cortex_syntax::lexer::lex;
use cortex_syntax::parser::parse;
use cortex_vm::Vm;
use support::Capture;

fn vm() -> Vm {
    let parsed = parse(lex("", 0).tokens, 0);
    let module = compile(&parsed.program, "test").expect("compile");
    Vm::new(module, Box::new(Capture::default()))
}

fn draws(seed: u64, count: usize) -> Vec<u64> {
    let mut vm = vm();
    vm.seed_rng(seed);
    (0..count).map(|_| vm.next_random()).collect()
}

#[test]
fn distinct_seeds_produce_distinct_streams() {
    let seeds: Vec<Vec<u64>> = [0, 1, 2, 3].iter().map(|seed| draws(*seed, 8)).collect();
    for left in 0..seeds.len() {
        for right in left + 1..seeds.len() {
            assert_ne!(
                seeds[left], seeds[right],
                "seeds {left} and {right} collide"
            );
        }
    }
}

#[test]
fn the_same_seed_reproduces_the_same_stream() {
    assert_eq!(draws(7, 16), draws(7, 16));
}

#[test]
fn seed_zero_still_produces_a_live_stream() {
    let values = draws(0, 8);
    assert!(values.iter().any(|value| *value != 0), "{values:?}");
}
