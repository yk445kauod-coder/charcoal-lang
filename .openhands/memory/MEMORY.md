# CharCoal (charcoal-v3) project memory

- Rust workspace at `/workspace/project/charcoal-v3`; crates: charcoal-syntax, charcoal-semantic, charcoal-bytecode, charcoal-vm, charcoal-std, charcoal-runtime, charcoal-cli, charcoal-conformance (+ future engine/pkg/wasm/robotics/ffi).
- M1a native core is complete (plan `.superpowers/sdd/2026-12-11-charcoal-v3-m0-m1a-native-core/`, tasks 1–19 ledgered). Latest functional commit `cdb9308`; lockfiles `6ec9ec7`.
- `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `bash scripts/m1a-acceptance.sh` pass. 25 conformance cases pass.
- Natural-language English syntax (no Arabic syntax): `fn`/`ret`, optional colons, `;`, braces or indentation, `set x to v`/`let x be v`, `repeat n times`, `for each x in xs`, `for i from a to b` (inclusive, desugars to `range(a, b + 1)`), `loop { }`, and comparisons `is`, `is not`, `is greater/more than`, `is less than`, `is at least/most`, `equals`, plus `&&`/`||`/`!`.
- Parser recovers at statement boundaries after an error (does not consume newline/`}`/`;` as a missing expression), so one typo does not cascade or swallow the next statement.
- Regex stdlib natives backed by the `regex` crate: `matches(text, pattern)`, `find(text, pattern)` (first match or null), `replace(text, pattern, replacement)` (all matches); invalid pattern is `CHC305`.
- CLI: `cargo run -p charcoal-cli --bin charcoal -- run examples/hello.coal`; `charcoalc build --bytecode <src> -o <app>` produces a self-contained launcher by appending `[bytecode][u64 len][CHARCOALBUNDLE...]`.
- Parser quirks fixed in M1a: top-level control-flow bodies must be compiled with `top=true` (otherwise assignments become locals); `for` emits `index < iter.len` in that order; `xs[1]` is an index only when `[` is adjacent to the previous token (so `len [1,2]` is a call); `abs -4` is parsed as a call argument when `-` is adjacent to the number.
- `charcoal-cli` integration tests run with cwd `crates/charcoal-cli`, so `crates/charcoal-cli/examples/hello.coal` mirrors root `examples/hello.coal`.
- Runtime diagnostics: CHC003 unknown name, CHC301 arithmetic/overflow/fuel, CHC302 type/arity, CHC303 call depth, CHC304 index/key. All runtime errors carry English + Arabic text.

- GitHub: private repo `yk445kauod-coder/charcoal` at https://github.com/yk445kauod-coder/charcoal (created 2026-12-11). Remote `origin` is clean, no token stored.
