use charcoal_runtime::run_source;

fn next(state: &mut u64) -> i64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 33) % 2001) as i64 - 1000
}

fn floor_div(a: i64, b: i64) -> i64 {
    let mut quotient = a / b;
    let remainder = a % b;
    if remainder != 0 && (remainder < 0) != (b < 0) {
        quotient -= 1;
    }
    quotient
}

fn floor_mod(a: i64, b: i64) -> i64 {
    a - b * floor_div(a, b)
}

#[test]
fn integer_arithmetic_matches_checked_reference_over_many_inputs() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut source = String::new();
    let mut expected = Vec::new();
    for _ in 0..300 {
        let a = next(&mut state);
        let b = next(&mut state);
        source.push_str(&format!("show {a} + {b}\n"));
        expected.push((a + b).to_string());
        source.push_str(&format!("show {a} - {b}\n"));
        expected.push((a - b).to_string());
        source.push_str(&format!("show {a} * {b}\n"));
        expected.push((a * b).to_string());
        if b != 0 {
            source.push_str(&format!("show {a} // {b}\n"));
            expected.push(floor_div(a, b).to_string());
            source.push_str(&format!("show {a} % {b}\n"));
            expected.push(floor_mod(a, b).to_string());
        }
        source.push_str(&format!("show {a} + {b} - {b}\n"));
        expected.push(a.to_string());
    }
    let result = run_source(&source, "arithmetic-properties").unwrap();
    let actual: Vec<&str> = result.output.lines().collect();
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(expected.iter()).enumerate() {
        assert_eq!(actual, expected, "line {index}");
    }
}
