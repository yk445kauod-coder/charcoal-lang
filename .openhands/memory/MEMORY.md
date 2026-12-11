# E++ (epp-v3) project memory

- Rust workspace at `/workspace/project/epp-v3`; crates: epp-syntax, epp-semantic, epp-bytecode, epp-vm, epp-std, epp-runtime, epp-cli, epp-conformance (+ future engine/pkg/wasm/robotics/ffi).
- M1a native core is complete (plan `.superpowers/sdd/2026-12-11-epp-v3-m0-m1a-native-core/`, tasks 1–19 ledgered). Latest functional commit `300706d`; lockfiles `6ec9ec7`.
- `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `bash scripts/m1a-acceptance.sh` pass. 20 conformance cases pass.
- CLI: `cargo run -p epp-cli --bin epp -- run examples/hello.epp`; `eppc build --bytecode <src> -o <app>` produces a self-contained launcher by appending `[bytecode][u64 len][EPPBUNDLE...]`.
- Parser quirks fixed in M1a: top-level control-flow bodies must be compiled with `top=true` (otherwise assignments become locals); `for` emits `index < iter.len` in that order; `xs[1]` is an index only when `[` is adjacent to the previous token (so `len [1,2]` is a call); `abs -4` is parsed as a call argument when `-` is adjacent to the number.
- `epp-cli` integration tests run with cwd `crates/epp-cli`, so `crates/epp-cli/examples/hello.epp` mirrors root `examples/hello.epp`.
- Runtime diagnostics: EPP003 unknown name, EPP301 arithmetic/overflow/fuel, EPP302 type/arity, EPP303 call depth, EPP304 index/key. All runtime errors carry English + Arabic text.
