# Changelog

All notable changes to Cortex are recorded here. Cortex was named CharCoal
before 4.0.0; older entries keep the historical name. Cortex follows Semantic
Versioning: breaking changes require a major release.

## [Unreleased]

### Added
- `try` accepts a `finally` block that runs after `catch`, before an error
  from the handler is re-raised, and before `return`/`break`/`continue` leaves
  the block; `try`/`finally` without `catch` is allowed.
- `error_kind(err)` groups errors into stable families, and `error_data(err)`
  reads the payload of a thrown dict.
- `try`/`catch` accepts an `else` block that runs only when no error was
  caught, before `finally`.
- `throw value from cause` records the original error; `error_cause(err)`
  returns it.
- Re-throwing a caught error (`throw e`) keeps its `CTX` code instead of
  collapsing into `CTX307`; `throw {"code", "message", "data"}` raises that code.


### Fixed

- `seed()` and the random initialisers now keep their stream per VM instead of
  in a process-global, so two VMs (or parallel test threads) seeded with the
  same value produce identical draws. This fixes flaky seed-reproducibility
  tests under parallel execution.
- `http_listen` with port `0` now prints `listening on <addr>`, and the HTTP
  integration tests read that port instead of probing a pre-picked free port.
  This removes the race that made `http_example_serves_get_and_post` flaky.

### Added

- `nn_optimizer(kind, lr, …)`, `nn_optimizer_step`, `nn_optimizer_state_dict`
  and `nn_optimizer_load_state_dict` bundle optimizer hyperparameters, step and
  moments in one dictionary while reusing the existing update code. Covers
  `adamw`, `momentum` and `sgd`, with parity and exact-resume tests.
- CI gate `scripts/check-ai-coverage.sh` fails when an exported `tensor_*`,
  `nn_*` or training native has no test reference. Tests for `nn_train`,
  `nn_eval`, `tensor_astype` and the optimizer object close the last gaps, so
  all 56 AI natives are covered.
- CI gate `scripts/check-docs.sh` checks the catalog package count and the TLS
  and tensor claims that drifted before; `examples/ml_tensor_xor.cortex` trains
  XOR with in-language autograd and is covered by
  `cargo test -p cortex-cli --test ml_example`.
- `docs/AI_GUIDE.md` documents the tensor/autograd/`nn` stack, and `docs/AI.md`,
  `docs/GPU.md`, `docs/STANDARD_LIBRARY.md` and `README.md` no longer overclaim
  dtypes, attention, optimisers or FFI.

- Conformance cases for a tiny training loop (`nn_training_loop`) and tensor
  autograd (`tensor_autograd`), plus a `tensor` fuzz target that exercises
  shape/dtype/index edge cases (NaN/inf, empty and mismatched shapes).
- In-language optimizers: `nn_apply_adamw` (decoupled AdamW with resumable
  `m`/`v` state) and `nn_apply_momentum` (momentum SGD) over `nn_parameters`,
  with parity tests against `adam_update` / `sgd_momentum_update`.
- Exact-resume checkpoints: `nn_parameters_to_lists` / `nn_parameters_from_lists`
  and `nn_optimizer_to_lists` / `nn_optimizer_from_lists` serialise weights and
  optimizer moments to JSON-friendly `{shape, dtype, data}` records.
- `nn_named_parameters(layer)` maps PyTorch-style dotted names (`0.weight`,
  `q_proj.bias`, …) to tensors in `nn_parameters` order.

## [4.2.7] - 2026-12-23

### Added

- Release artifacts are rebuilt from the current catalog: `cortex version
  --json` reports the build commit and catalog revision, and
  `scripts/release-smoke.sh` compiles every catalog package (including `cache`
  and `models`) in CI and in the release workflow.
- Numeric finite-difference gradient checks for `matmul`, `softmax` and `relu`
  composites in the tensor autograd tests.
- Package catalog: 100 packages and 1204 exported functions, including the
  `tandem`, `kairos`, `metamorph`, `verdict`, `blueprint`, `argus`, `keystone`,
  `aegis`, `polyglot`, `tally`, `gauge`, `almanac`, `prism`, `lens`, `echo`,
  `cadenza`, `impulse`, `reagent`, `helix` and `nova` suite. Every package now
  has a behavior case, enforced by the CLI tests.
- Default parameter values (`func greet name greeting="Hello"`), variadic
  parameters (`func log *parts`), and tuple unpacking (`set a, b to [1, 2]`
  or `a, b = [1, 2]`).
- Decorators: `@name` applies a function to the following function or class.
- Method-call syntax `obj.method(args)`.
- HTTP client natives: `http_get(url)`, `http_post(url, body[, content_type])`
  and `http_request(method, url[, headers][, body])` for blocking HTTP/1.1
  calls from Cortex programs.
- TCP client natives: `tcp_connect(host, port)`, `tcp_send(socket, text)`,
  `tcp_recv(socket[, max_bytes])` and `tcp_close(socket)`.
- `serialize(value)` and `deserialize(text)` for type-tagged round trips of
  lists, dictionaries, sets, class instances, non-finite floats and cycles.
- Keyword arguments in calls: `canvas_text(text="Hi", x=10, y=20, size=14,
  color="red")`. User functions, methods and constructors bind by parameter
  name; selected builtins expose named parameters. Unknown, duplicate or
  missing names are `CTX302`, and a positional argument after a keyword is
  `CTX204`.
- Bitwise operators `&`, `|`, `^`, `~`, `<<` and `>>`.
- Operator overloading through `__add__`, `__sub__`, `__mul__`, `__div__`,
  `__floordiv__`, `__mod__`, `__pow__`, `__eq__`, `__lt__`, `__le__`,
  `__gt__`, `__ge__` and their reflected `__r...__` forms.
- Sets: `{1, 2, 3}` literals, set comprehensions, O(1) membership, and
  insertion-order-preserving `add`, `remove`, `contains`, `union`,
  `intersect`, `difference` and `to_list`.
- List, dictionary and set comprehensions, plus conditional expressions
  `value if condition else other`.
- Collection helpers: `top_k_key`, `copy`, `deepcopy`, `without_key`, `batch`,
  `split_dataset`, `count_by`, `group_by`, `chain`, `product`, `combinations`
  and `zip_longest`.
- Training helpers: `transpose`, `logsumexp`, `log_softmax`, `cross_entropy`,
  `mse`, `mae`, `binary_cross_entropy`, `sgd_update`,
  `sgd_momentum_update`, `adam_update`, `lr_step`, `lr_cosine`,
  `clip_grad_norm`, `seed`, `normal_random`, `xavier_uniform`,
  `kaiming_uniform` and `rand_matrix`.
- Checkpoint and process helpers: `save_floats`, `load_floats`, `save_state`,
  `load_state`, `flush`, `log_debug/info/warn/error`, `log_set_level`,
  `log_to_file`, `cwd`, `chdir`, `run_process`, `parse_args` and
  `canvas_save`.
- Time helpers `parse_time`, `format_epoch`, `time_add` and `time_diff`.
- `layer_norm` and `rms_norm` accept the documented optional epsilon.

### Changed

- Bytecode format is now 5. Function prototypes store `variadic` and `defaults`,
  so the runtime rejects older modules instead of guessing; version 5 adds
  `UnpackCheck` for length-checked tuple unpacking.

### Fixed

- Very long flat expression chains now raise `CTX002` instead of
  overflowing the native stack, and the AST is dropped iteratively.
- `cortex fmt` and `cortex lint --fix` parse before writing, so syntax errors
  are reported and invalid files are left untouched; `fmt --indent` no longer
  strips indentation from colon blocks.
- Unterminated f-string interpolations report `CTX002` at the opening brace,
  and diagnostics inside interpolations point inside the string.
- Non-UTF-8 source files report a structured `CTX001` diagnostic instead of an
  unstructured I/O error.
- `-9223372036854775808` parses as `i64::MIN`, and malformed exponents such as
  `1e` report `CTX001` instead of silently splitting into `1` and `e`.
- A required parameter after a defaulted one is rejected with `CTX204`
  instead of being accepted and leaving the required slot unusable.
- Tuple unpacking requires the number of values to match the number of
  targets; both extra and missing values raise `CTX302` with the counts.
- `&=`, `|=`, `^=`, `<<=` and `>>=` are recognised as compound assignments.
- `union`, `intersect` and `difference` accept a list or set as either
  operand; the result follows the receiver's type.
- `deserialize` deduplicates set elements through the normal hash/equality
  path, so malformed payloads cannot create a set with duplicates.
- `pad_left` and `pad_right` truncate multi-character fills to the requested
  width, counting Unicode scalars.
- `format_epoch` validates `strftime` specifiers and raises `CTX302` instead
  of panicking into `CTX399`; format arguments report "a string format".
- `load_state` and `load_floats` validate header lengths with checked
  arithmetic before allocating and report `CTX311` for crafted or truncated
  checkpoints instead of aborting the process.
- The HTTP client rejects caller-supplied framing and hop-by-hop headers
  (`Host`, `Content-Length`, `Transfer-Encoding`, `Connection`, `TE`,
  `Trailer`, `Upgrade`, `Keep-Alive`, `Proxy-*`) with `CTX302`, emits exactly
  one `Host` and `Content-Length`, and folds repeated response headers into
  one comma-separated entry.
- Chunked HTTP responses are decoded incrementally, so chunk size lines,
  bodies and trailers may span TCP reads.
- Negative `repeat_text`/`repeat_list` counts report the valid range.
- `cortex test` treats `exit(0)` as a pass and reports non-zero exits clearly.
- Undefined one-character names no longer suggest unrelated identifiers.
- `for ... from ... to ...` uses an inclusive range that reports `CTX314` at
  the `i64::MAX` boundary instead of `CTX301`.
- `csv_stringify` quotes empty fields so they round-trip, and rejects rows with
  no fields instead of silently dropping them. `csv_parse` rejects text after a
  closing quote, unterminated quotes and stray quotes in unquoted fields.
- `pkg install` reports an already-installed package and leaves the file alone
  unless `--force` is given; `pkg remove` deletes the matching `.sig` file.
- `pkg search` and `pkg info` work outside a project, like `pkg list`.
- The LSP returns a JSON-RPC `-32700` parse error for malformed bodies, and the
  DAP reports the same problem instead of exiting silently.
- `/v1/completions` honours the OpenAI `max_tokens` field.
- `http_listen` rejects requests that combine `Transfer-Encoding` with
  `Content-Length` (or repeat `Content-Length`), parses absolute-form request
  targets into path and query, and omits the body from `HEAD` responses while
  keeping `Content-Length`.
- `read_file` and `read_bytes` reject devices, FIFOs and other non-regular
  files instead of blocking forever, and cap reads at 64 MiB.
- `canvas_text`, `canvas_text_width` and `canvas_text_height` reject font
  sizes outside 1..=1024 instead of attempting unbounded glyph rendering.
- `format_time` reports `CTX302` for invalid `strftime` specifiers instead of
  panicking inside `chrono`.
- Method lookup walks the whole base chain (cycle-safe) instead of stopping
  after 101 ancestors.
- Indentation blocks nest inside brace blocks, and `class` declarations inside
  functions or brace blocks report `CTX204` instead of an indentation error.
- `match` accepts list and dictionary literal patterns, compared structurally.
- `CTX003` underlines only the undefined identifier instead of the enclosing
  expression or statement.
- `html_unescape` decodes decimal and hex numeric references, `&apos;` and
  `&nbsp;` in a single pass, so `&amp;lt;` is not double-decoded.
- Wall-clock timeouts raise `CTX313`, distinct from arithmetic `CTX301`.
- The IDE `/api/health` endpoint enforces the trust check and no longer leaks
  the absolute project root.
- `cortex code --png` keeps Arabic identifiers in source order instead of
  reversing the trailing segment of a line.

## [4.2.6] - 2026-12-18

### Added

- Multiline strings (`"""..."""`), trailing-operator line continuation, and
  parenthesized function parameters such as `func add(a, b)`.
- `map`, `filter`, `reduce`, `sort_desc(list, key)` and named-function keys
  make collection transforms usable without lambdas.
- Vector and tensor helpers: `v_add`, `v_sub`, `v_mul`, `v_div`, `v_scale`,
  `v_exp`, `v_tanh`, `v_relu`, `v_sum`, `v_max`, `v_min`, `zeros`, `filled`
  and full-precision `matmul_f64`.
- Math helpers: `sinh`, `cosh`, `tanh`, `erf`, `erfc`, `log1p`, `expm1`,
  `pow`, `round(x, digits)` and `to_fixed`.
- `sha256`, `sha512`, `sha256_bytes`, `sha512_bytes`, `hmac_sha256`,
  `secure_compare`, `random_bytes` and `uuid`.
- `trim_start`, `trim_right`, `is_number` and `to_number` text helpers.
- `mkdir`, `mkdir_all`, `delete_file`, `rm`, `move`, `atomic_write` and
  `atomic_write_bytes` file helpers.
- `terminal_width`, `terminal_height` and `terminal_size`.
- `http_listen` request dictionaries now include `id`, `body_bytes` and
  `body_base64`; handler failures return `X-Request-Id` and log it.
- A function can now update an existing module-level binding with `set` or
  `+=`; parameters still shadow globals.
- `cortex run FILE --flag` forwards flags after FILE to the program without
  requiring `--`.
- `use` imports now work in a single file outside a project, resolved next to
  the file.
- `x in y` and `x not in y` test list membership, substring presence and
  dictionary keys.
- `range(end)` defaults the start to zero, matching Python.
- Slice syntax `xs[a:b]`, `xs[:b]`, `xs[a:]` and negative bounds for lists and
  strings.
- `f"..."` and `f"""..."""` strings interpolate `{expression}` values; use
  `{{` and `}}` for literal braces.
- `lambda x, y: expr` function literals, usable directly as `map`, `filter`,
  `reduce`, `sort_by` and `top_k` arguments.

### Changed

- Wall-clock timeouts now raise `CTX313`; `CTX301` is reserved for arithmetic
  errors, overflow and division by zero, so callers can distinguish a
  retryable deadline from a programming error.
- `--heap` and `CORTEX_HEAP` accept `kb`/`mb`/`gb` suffixes such as `512mb`.

### Fixed

- `CTX310` now includes the current heap limit and points at `--heap BYTES`.
- Capacity limits report `CTX314` and name the active limit instead of reusing
  `CTX301`.
- `cortex run` streams output as it is produced instead of buffering it.
- Reserved words used as function names or assignment targets now produce a
  clear `CTX002` diagnostic.
- Timeout messages name the active limit and suggest `--timeout`/`--no-timeout`.
- `assert` and `assert_eq` accept an optional message.
- `random_bytes` and `uuid` read OS randomness instead of the VM PRNG.
- Diagnostics at the end of an expanded file map back to that file, and a
  trailing operator in an imported file no longer continues into the caller.
- `cortex run FILE -- --flag` exits with the program's status, including
  `exit(0)`.
- The `syntax-v2` lexer now matches legacy continuation and multiline-string
  tokens.
- `syntax-v2` accepts parenthesized parameters and reports reserved words with
  the same `CTX002` guidance as the legacy parser.
- An escaped multibyte character inside an f-string no longer panics the lexer.
- `/api/health` is reachable without an IDE session token again, so the
  end-to-end IDE smoke test can start.
- `cargo-deny` ignores the unmaintained `chrono` and `chrono-tz` advisories
  until a maintained replacement is available.
- `layer_norm` and `rms_norm` accept the documented optional `epsilon`
  argument instead of rejecting it with `CTX302`.
- The editor draws Arabic identifiers at their logical column, so
  `let س = 3` no longer renders as `let 3 = س`.
- `/api/health` is token-free but still rejects cross-origin callers, so it
  cannot leak the absolute project root to another site.

## [4.2.5] - 2026-12-18

### Added

- `cortex code FILE [--png FILE] [--wrap]` opens the pure `cortex-editor`
  core headlessly; `--png` writes the rendered frame.
- `cortex-editor` provides a rope buffer, branching undo tree, multi-cursor,
  grapheme and bidi-aware movement, per-line highlighting, soft wrap, gutter,
  selections, breakpoints, squiggles and deterministic frame output.
- `softmax(values, rows, columns)`, `layer_norm(values, weight, bias, rows,
  columns[, epsilon])` and `rms_norm(values, weight, rows, columns[, epsilon])`
  join `matmul` as native tensor primitives. A 512x512 `matmul` measures about
  18 ms and 14.9 GFLOP/s on the reference CPU kernel
  (`benchmarks/bench_neural.cortex`).
- `cortex fmt --indent[=N]` re-indents brace-delimited blocks while preserving
  strings, escapes and comments.
- `cortex test` gains `--filter`, `--watch`, `--timing`, `--list`,
  `--allow-empty` and `--test-timeout`.
- `cortex run --stack FRAMES` sets the call-depth limit, and deep recursion
  raises a catchable `CTX312` stack-overflow error.
- The brand kit under `brand/` is the source of truth for tokens, icons,
  splash, Arabic and Latin lockups and the About metadata.
- `read_bytes`, `write_bytes`, CSV helpers, colour parsing, locale-aware
  sorting and ordered set operations expand the standard library.
- Foreign-syntax diagnostics explain `^`, `?`, `->`, `//`, `/* */`, `??` and
  `...`, and string escapes accept real `\u` and `\x` forms.

### Changed

- **Output format:** strings nested inside lists and dictionaries are quoted
  and escaped, and whole floats print with a decimal point (`1.0`). Top-level
  `show "text"` still prints unquoted text. Programs that compare or snapshot
  `str(dict)`/`str(list)` output must be updated.
- `cortex run` and `cortex repl` enforce the 30-second wall-clock default
  across bytecode, native calls and `sleep`; `--timeout SECS`, `--timeout 0`
  and `--no-timeout` still override it. A one-line warning is printed at 80%
  of the limit. Long-running I/O scripts need an explicit limit.
- Hugging Face downloads validate `model_type`/architecture before fetching
  weights, and Arabic normalization keeps `ى` and other letters intact.
- Dictionaries hash integer and float keys in one domain (`1 == 1.0`), index
  scalar keys after 16 entries, and keep structural equality for list/dict keys.

### Fixed

- Native panics become catchable `CTX399` errors instead of aborting the VM.
- Wall-clock deadlines are checked before and after every native call and
  every 1024 ticks, so a native loop cannot overrun `--timeout`.
- `--timeout` no longer stops at the first I/O wait; `http_listen` and window
  loops clear the default deadline and rely on their own shutdown paths.
- Inherited base methods resolve correctly, and `str`/`type` return real
  values instead of placeholders.
- The parser fuzz gate caps the corpus, preserves crash artifacts and no
  longer dies from the 2 GB RSS default; the nightly limit is 4 KiB per input.
- The tokenizer treats literal `<unk>`, `<bos>`, `<eos>` and `<pad>` text as
  ordinary bytes, so encoding and decoding no longer drops it; the fuzz smoke
  test covers this regression.
- Editor frame goldens render with the bundled DejaVu Sans on every platform
  instead of a system sans font.
- `cortex fmt` documentation now matches `--indent`, and `#50`'s four-argument
  `http_listen` form is documented consistently.

## [4.2.4] - 2026-12-17

### Added

- `text_builder`, `push_str`, `builder_len` and `builder_text` alias the
  longer text-builder builtins, and passing a plain string to `push_str`
  points at `text_builder()`.

### Changed

- `cortex test --timing` prints per-test durations and a slowest-first summary;
  the final line reports total time, `--json` adds `duration_ms`, an empty run
  exits 1 (use `--allow-empty`), and an unmatched `--filter` says
  `0 tests matched "..."` and exits 1.

### Fixed

- `+=`, `-=`, `*=`, `/=`, `//=`, `%=` and `**=` are parser sugar for
  `x = x OP value` on names, indexes and members.

## [4.2.3] - 2026-12-17

### Added
- `sort_by(list, comparator)` and `top_k(list, count, comparator)` use a
  Cortex callback; the stable merge sort propagates comparator errors and
  cannot panic on an inconsistent comparator.
- `items(dict)` returns insertion-ordered `[key, value]` pairs.
- `append_file(path, text)` complements `write_file` in the native host,
  sandbox and browser stubs.
- `cortex run --stats` reports wall-clock time after a successful run.
- `http_listen(bind, handler[, max_requests])` serves HTTP/1.1 GET and POST
  requests from Cortex with request dictionaries and response dictionaries;
  `examples/http/hello.cortex` is covered by a CI integration test.
- `text_builder_new`, `text_builder_push`, `text_builder_len` and
  `text_builder_finish` accumulate strings in place, avoiding quadratic
  concatenation in loops.
- `remove_key(dict, key)` and `remove_at(list, index)` complete collection
  mutation; `remove_at` accepts negative indexes.
- `make_dir`, `make_dir_all`, `remove_file`, `rename` and `copy_file` complete
  the sandbox-aware file API, and `path_join`, `path_dirname`,
  `path_basename` and `path_ext` remove platform-specific string handling from
  user programs.
- `matmul(a, b, rows, inner, columns)` exposes the CPU/GPU matrix kernel to
  Cortex; the reference kernel uses cache-friendly k-i-j ordering.
- `ai_load`, `ai_generate` and `ai_forward` are available when `cortex-std` is
  built with the `ai` feature, which the `cortex` CLI enables by default.
  `examples/ai/generate.cortex` and a tiny-model CLI test cover the path.
- `cortex ai generate` and `cortex ai chat` accept `--repetition-penalty`
  (default 1.1) and `--no-repeat-ngram`; generation defaults no longer loop on
  small models.
- `CTX003` suggests the closest known name, and lexer errors explain that `--`,
  `++` and `^` are not Cortex operators.

### Changed
- Runtime diagnostics now report 1-based columns. The line table packs line and
  column into one `u32`, so existing `.cortexc` artifacts still load and report
  column 1.
- Program output streams to stdout while a program runs; `--json` and
  `--window` keep buffered output.
- Conversion and comparison errors include the offending value and operand
  types.
- `cortex run` and `cortex repl` now default to a 30-second wall-clock limit.
  `--timeout 0` and `--no-timeout` disable it; `--timeout SECS` overrides it.
  This restores a terminating default after `--fuel` was removed.
- `docs/HOST_IO.md` and `docs/CLI_REFERENCE.md` now state that `--sandbox` is a
  filesystem jail only; untrusted code also needs an empty environment and no
  network, preferably in a container or VM.

- Dictionaries now use an insertion-ordered hash index with an in-repo
  FxHash-style hasher. Lookups and inserts are O(1) average for scalar and
  string keys while `keys()`, `values()`, iteration and JSON output keep
  insertion order. List and dictionary keys keep the structural-equality
  fallback because their equality can recurse through cycles.
- Key hashing rules: `Int` and `Float` share a hash domain because `1` and
  `1.0` compare equal; integers are hashed through `f64` and exact equality
  still resolves collisions. `-0.0` is normalised to `0.0`; `NaN` hashes like
  any float but is never equal to itself, so a NaN key cannot be found again.
  Strings hash by content; other object kinds hash by identity.

### Fixed
- `sort_by` and `top_k` no longer reject a valid function comparator
  (`tests/conformance/cases/sort_by`).
- `top_k` reads its comparator from the third argument
  (`tests/conformance/cases/sort_by`).
- Runtime errors now point at the failing call or operator instead of the
  statement start (`cortex-bytecode/tests/locations.rs`,
  `cortex-runtime/tests/diagnostics.rs`).
- Comparator exceptions and async comparators are rejected, and an
  inconsistent comparator cannot panic the host
  (`cortex-runtime/tests/regressions.rs`).
- `--stats` is covered by `cortex-cli/tests/cli.rs`.
- `method` and `function` keep their spelling when used as member names, so
  `request.method` works instead of resolving to the canonical `func` keyword.
- `has_key`, `dict.get`, and dictionary property reads/writes no longer clone
  the whole dictionary. This removes the quadratic behaviour in text models
  that called `has_key` once per token.
- A NaN dictionary key is now found and overwritten by later NaN keys instead
  of adding an unreachable entry on every insert. `nan == nan` still evaluates
  to false in expressions.
- `clamp_num(value, low, high)` reports `CTX302` when `low > high` for both
  integer and float arguments instead of panicking on the integer path.
- NaN ordering comparisons now return false instead of raising `CTX302`, and
  `round`/`floor`/`ceil` return NaN instead of zero. New `is_nan`, `is_finite`
  and `is_infinite` predicates expose the float state.
- `0 ** -1` now raises `CTX301` like `1 / 0` instead of returning infinity.
- `cortex check --json` now fills `line` (and project `column`); `cortex doctor`
  reports the warning count and accepts `--strict`; `cortex plugin run` rejects
  unknown hooks with the valid list; `assert_eq` reports `left != right`
  instead of reversing expected/got.
- `http_listen` now keeps serving after a handler error: the client gets a
  `500`, an optional `on_error(message)` runs, and the next connection is
  accepted. Oversized headers answer `431`, oversized bodies `413`, and
  `Transfer-Encoding: chunked` without `Content-Length` `411`. Binding a
  non-loopback address prints a warning. Docs warn that `request.path` is raw
  and must not be used as a filesystem path without validation.
- Native `cortex run` now fails with `CTX302` and an Arabic/English message
  when a program calls `web_render`, `web_title`, `web_css`, `web_route`,
  `web_storage_*`, `web_fetch`, `web_post` or `web_request`; previously the
  call was a silent no-op. The web target keeps the same behavior.
- `cortex migrate` now rewrites identifiers and unquoted paths only. String
  literals and comments stay byte-identical; strings that still contain a
  legacy token are reported as manual actions with file and line.
  `--dry-run` prints a per-line diff.
- 100k string-key inserts plus lookups take 158 ms in release (203 ms before)
  and 20k insert + `has_key` calls take 26 ms in release (7.7 s before) in
  `cortex-vm/tests/dict_semantics.rs`.

## [4.2.2] - 2026-12-17

### Added

- CI coverage gate: `scripts/coverage.sh` enforces 80% line coverage for
  `cortex-vm`, `cortex-bytecode`, `cortex-syntax` and `cortex-runtime`, and 70%
  for the workspace. The 4.2.1 baseline is VM 80.32%, bytecode 83.94%, syntax
  87.90%, runtime 90.00% and workspace 71.78%.
- `scripts/check-panics.sh` rejects `unwrap`, `todo!` and `unimplemented!` in
  production VM/bytecode code; CI and `m1a-acceptance.sh` run it.
- `scripts/check-disk.sh` fails at 90% filesystem use and prints the largest
  build caches, so a local or CI build cannot silently fill the workspace.
- Nightly fuzzing workflow for the parser, VM and tokenizer targets with
  committed seed corpora under `fuzz/seeds/`.
- `--heap` and `--timeout` on `cortex repl`; the TUI, debugger and DAP honour
  the same limits through `CORTEX_HEAP` and `CORTEX_TIMEOUT_SECS`.
- Conformance cases for stdlib collections/text/math/encoding, Unicode
  grapheme width, JSON round-trip, arithmetic/index/property errors and
  catchable/uncaught stack overflow.
- `docs/DEFECTS.md` severity policy and register; `docs/PRODUCTION_READINESS.md`
  records the measurable release gates.

### Changed

- Removed VM fuel, `--fuel`, and `CORTEX_FUEL`; execution now has no instruction
  budget. Deep recursion raises `CTX312` stack overflow at 1,000 frames. Use
  `--timeout`/`CORTEX_TIMEOUT_SECS` or an external CPU limit for untrusted code.
- Dictionaries now build a lazy hash index for hashable keys after 16 entries,
  so large-dictionary lookups are no longer linear. Small dictionaries and
  non-hashable list/dict keys keep the linear path.
- Added `scripts/e2e-ide.mjs` and an `ide-e2e` CI job: headless Chromium loads
  the built Vite IDE, opens `main.cortex`, clicks Run and checks the runtime
  output console.
- Added an independent user-level package trust root. `cortex pkg trust
  --global`, `untrust --global` and `keys --global` manage
  `$XDG_CONFIG_HOME/cortex/trusted-keys.txt` (or `CORTEX_TRUSTED_KEYS_FILE`);
  `CORTEX_TRUSTED_KEYS` supplies keys directly. A non-empty global store takes
  precedence over project `trusted_keys` for registry installs and `pkg verify`,
  so a package manifest cannot choose its own verification keys.
- Stack traces are capped at 50 frames with an omission marker, so deep
  recursion cannot flood stderr.
- `ReplSession` keeps its `RunOptions` across `:clear`, so heap and timeout
  limits persist for the whole session.

### Fixed

- Large dictionaries no longer degrade to linear lookup after 16 entries; the
  lazy hash index keeps average lookup near constant while small maps and
  non-hashable keys stay linear.
- The IDE Run button no longer fails with `CTX100 cannot start cortex` when
  `CORTEX_BIN` is unset; the browser E2E script now finds the sibling
  `target/debug/cortex` binary.
- `cortex pkg verify` and registry installs use an independent user-level trust
  root when configured, so a package manifest cannot select its own
  verification keys (defect PR-01).

## [4.2.1] - 2026-12-16

### Added

- `cortex-syntax-v2` Phase 1a/1b: a lossless rowan token tree that preserves
  comments and whitespace, legacy-parity AST and diagnostics,
  `lower_to_legacy()` for the existing bytecode compiler, and a salsa 0.28.5
  tracked `SourceText -> Parse` query with memoization and invalidation tests.
  Parity covers 53 conformance cases, 20 examples and 40 packages.
- `cortex-runtime` optional `syntax-v2` feature with
  `CORTEX_SYNTAX_ENGINE=legacy` as a rollback selector; `cortex-engine`,
  `cortex-cli` and `cortex-conformance` pass the feature through.
- `cortex-syntax-v2` now uses a `logos` tokenizer that reproduces the legacy
  token stream and diagnostics, adds leaf token kinds and typed
  `SourceFile`/`Statement`/`Expression`/`Block` wrappers, and wraps statements
  inside indented and brace blocks.
- `cortex-syntax-v2` criterion parse benchmark and
  `benchmarks/baseline-syntax.json` record the 1.55x Phase 1a overhead
  (legacy 100.76 µs vs v2 156.37 µs on 400 copies of `hello.cortex`).
- `docs/rfc/0001-platform-transformation.md` records the measured 4.2.0
  baseline, the strangler architecture, dependency decisions, Phase 1 file
  plan, differential tests, benchmark/security/migration/release plans and the
  risk register.
- `scripts/clean-dev.sh` removes large debug build caches, fuzz output and
  stale local archives; `--aggressive` performs a full `target` cleanup.
- `.github/workflows/cleanup.yml` deletes GitHub Actions caches older than 14
  days and workflow artifacts older than 30 days.
- `docs/DEVELOPMENT.md` documents the disk budget and cleanup workflow.
- `scripts/check-vm-construction.sh` rejects direct `Vm::new(` in the CLI and
  IDE production sources; the CI `test` job and `m1a-acceptance.sh` run it, so
  entry points must use `cortex_runtime::new_vm()` and install the standard
  library.
- A `tokenizer` fuzz target and `scripts/fuzz-tokenizer.sh` round-trip arbitrary
  UTF-8 through the trained BPE tokenizer; CI runs 1,000,000 fuzz iterations.

### Changed

- Tokenizer training now sets `unk_token = "<unk>"`, `byte_fallback = true` and
  `initial_alphabet(ByteLevel::alphabet())`, so every byte and Unicode scalar
  survives encode/decode. A deterministic 1,000,000-character round-trip test
  covers Arabic, emoji and control characters. Cortex checkpoints whose
  tokenizer lacks byte fallback are rejected with an explicit "retrain with
  Cortex 4.2.1 or newer" message instead of failing later in generation.
- `cortex ai finetune` reports `base parameters`, `LoRA` and `total` separately;
  `base` excludes the adapters instead of labelling the total as the base.
- The REPL accepts multi-line `func`, `class` and `for`/`while` blocks,
  evaluates each block once, and keeps definitions and `:load` imports for
  later snippets; `:clear` resets them.
- The embedding/RAG path is covered end to end through the CLI:
  `ai train-embedding` -> `ai rag index` -> `ai rag search` -> `ai embed`
  in one test, plus a local Hugging Face API mock that checks the `/splits`
  URL encoding and `Authorization: Bearer` token without network access.
- List append is verified amortised O(1): the release benchmark now measures
  100,000 pushes at 54 ms (2k 27 ms, 10k 27 ms, 50k 40 ms), and the debug
  regression test `push_100k_finishes_with_linear_growth` runs in 0.52 s.
  `concat` reserves the merged capacity before extending.
- MSRV raised from 1.85 to 1.88 to use patched salsa 0.28.5. Salsa 0.28.2
  and older are affected by RUSTSEC-2026-0308 (use-after-free); 0.28.5 is the
  newest patched release that builds on Rust 1.88.
- `docs/CONTRIBUTING.md` now states that `main` is the default integration
  branch and that side branches or pull requests are opt-in.
- `scripts/m1a-acceptance.sh` runs the safe cleanup after a successful
  acceptance run; `CORTEX_SKIP_CLEAN=1` keeps artifacts.

### Fixed

- `cortex debug` and `cortex dap` install the standard library again. The
  debugger had built `Vm::new` directly, so every stdlib call and every
  `for ... from ... to` loop failed with `CTX003: undefined name` even though
  `cortex run` worked. Regression tests:
  `debug_runs_stdlib_calls_like_run`,
  `debug_runs_for_from_loop_with_body_breakpoint`,
  `dap_runs_stdlib_and_for_from_loop`; the gate is
  `scripts/check-vm-construction.sh`.
- The 4.2.0 REPL was stateless: every line recreated the VM, so definitions
  disappeared. 4.2.1 keeps one VM and symbol table, keeps globals/functions/
  classes/imports after a runtime error, and resolves recursive functions from
  later snippets. Regression tests cover `set x to 41; 1/0; show x` and
  `fact(5) == 120`.
- The IDE `/api/run` response preserves the child's real `CTX` code, file, line,
  column and Arabic message instead of collapsing every failure to `CTX100`.
- VM execution now honours a wall-clock deadline (`CTX301`) and the CLI/IDE/AI
  serve paths surface timeouts as failures rather than successful results.

## [4.2.0] - 2026-12-16

### Added

- `cortex-gpu` portable compute kernels (vector add, matmul, softmax, layer
  norm and RMS norm) written once in CubeCL and compiled for CUDA, HIP/ROCm,
  Metal and WebGPU/WGSL, with a CPU reference and checksum tests.
- `cortex ai gpu` runs the kernels, lists compiled backends and reports JSON
  checksums and timing.
- `cuda` and `metal` features move Cortex checkpoints,
  embeddings and Hugging Face adapters to Candle GPU devices. `--device` and
  `CORTEX_DEVICE` select `auto`, `cpu`, `cuda:N` or `metal:N`; model commands
  fail clearly when a backend is not compiled instead of silently using CPU.
- `docs/GPU.md` documents build features, kernel coverage and the remaining
  ROCm/WebGPU model-execution gap.
- `cortex ai generate --stop TEXT` and template-aware stop sequences in chat
  and `/v1/chat/completions`, so models no longer continue into the next turn
  after `</s>`, `<|im_end|>` or `<|user|>`.
- Optional `cortex ai serve --cors-origin ORIGIN` for browser frontends; CORS
  stays disabled by default and `*` is documented for local development only.
- `cortex ai inspect` now describes Hugging Face Llama/Mistral and
  BERT/XLM-R/DistilBERT checkpoints from `config.json` without loading weights.

### Changed

- `docs/AI.md`, `README.md` and `docs/CORTEX_TRANSFORMATION_REPORT.md` no
  longer describe the runtime as unconditionally CPU-only.
- CubeCL is optional in `cortex-gpu`; CPU-only builds no longer link the GPU
  runtime, keeping the CLI binary and short-command startup small.
- `scripts/bench.py` subtracts process startup and ignores sub-10 ms scheduler
  noise, so the performance gate measures VM work instead of binary size.

### Fixed

- Quantized Hugging Face checkpoints (bitsandbytes/GPTQ/AWQ) fail with an
  actionable "download full precision" error instead of a Candle shape panic.
- `cortex ai inspect` no longer reports "unsupported model type" for Hugging
  Face checkpoints.

## [4.1.0] - 2026-12-16

### Added

- `cortex ai finetune` for Cortex and Hugging Face checkpoints: instruction,
  chat and plain-text corpora; full fine-tuning; LoRA adapters with
  `lora.json` + `lora.safetensors`; QLoRA by quantizing the base before
  adapter training.
- `cortex ai quantize` writes 4-bit or 8-bit weight-only checkpoints
  (`model.q4`/`model.q8`, `quantization.json`) and `inspect` reports the
  quantization bits, LoRA config and adapter parameter count.
- `cortex ai chat` interactive loop with simple, ChatML and Llama-2 templates,
  automatic template detection, history, control-token trimming, JSON output
  and optional RAG grounding.
- `cortex ai self-improve` builds extractive instruction data from local
  documentation and runs one or more fine-tuning iterations without Python or
  another language.
- `POST /v1/chat/completions` OpenAI-style chat endpoint on `cortex ai serve`.
- Fine-tuned Hugging Face Llama/Mistral checkpoints convert BF16/F16 weights
  to F32 for training and save F32 safetensors.

### Fixed

- AI commands run on a 64 MiB stack, fixing a Windows stack overflow during
  tiny-model training.
- Adapter-only `lora.safetensors` files are loaded by name instead of being
  treated as full model checkpoints.

## [4.0.0] - 2026-12-14

### Changed

- **BREAKING:** renamed the language, compiler, VM, standard library, CLI,
  IDE, LSP, DAP, WASM runtime, packages and documentation from CharCoal to
  Cortex.
- Source files use `.cortex`; compiled bytecode uses `.cortexc`; project
  manifests are `cortex.toml` and lockfiles are `cortex.lock`.
- The CLI is `cortex`; `cortexc` remains a compiler alias. Environment
  variables use the `CORTEX_` prefix.
- Diagnostics use the `CTX` prefix (`CTX001`…), replacing `CHC`.
- Bytecode magic is `CORTEX\0\0`; bundle magic is `CORTEXBUNDLE\0\0\0\0`.
  Bytecode and bundles produced by CharCoal are intentionally rejected.
- The TUI banner is an ASCII CORTEX wordmark.

### Added

- `cortex migrate [PATH] [--dry-run] [--json FILE]` migrates a CharCoal tree:
  rewrites text, renames files and directories, skips `.git`, `target`,
  `node_modules`, `dist` and symlinks, and reports binary files that need a
  rebuild. Exit codes: `0` migrated, `1` manual actions remain, `2` invalid
  path, `3` write failure.
- `docs/MIGRATION_CHARCOAL_TO_CORTEX.md` documents the mapping and rollback.
- **`cortex-ai` and `cortex ai`**: byte-level BPE tokenization, a CPU
  decoder-only transformer with causal multi-head attention, safetensors
  checkpoints, AdamW training and temperature/top-k/top-p generation.
  Commands: `train`, `eval`, `serve`, `generate`, `tokenize`, `inspect`.
  Training has a validation split, loss/perplexity reporting, gradient
  clipping, warmup, cosine decay and weight resume. `serve` exposes the model
  over a bearer-authenticated local HTTP API with bounded body/prompt size,
  concurrency and request timeouts. Optional Arabic normalization removes
  diacritics, tatweel and bidi controls, folds alef/yaa variants and converts
  Arabic-Indic digits; `cortex ai normalize` exposes the same rules. CPU-only;
  no GPU, ONNX, quantization or external LLM fine-tuning yet.

### Added

- Bi-encoder embedding models with in-batch contrastive training, mean/CLS
  pooling, L2 normalization, validation loss and resume.
- RAG chunking, portable `corpus.rag` indexes, cosine + BM25 hybrid retrieval,
  citation-aware prompts and `cortex ai rag index|add|search|query`.
- `cortex ai rag add` appends new documents to an existing index without
  re-embedding old chunks.
- Hugging Face datasets-server and Hub client: `cortex ai hf splits|dataset|model`,
  `HF_TOKEN` authentication, paginated rows, bounded downloads and safe paths.
- Hugging Face embedding inference for BERT, XLM-RoBERTa and DistilBERT,
  used by `embed`, `rag index` and `rag search`.
- Hugging Face causal inference for Llama and Mistral checkpoints, used by
  `generate`, `rag query --generator-model` and `serve`.
- Hugging Face checkpoints load from a single safetensors file, a sharded
  safetensors index, or `pytorch_model.bin`; sharded indexes and PyTorch
  weights are resolved automatically.
- `cortex ai serve` exposes `/v1/embeddings` and `/v1/rag` when started with
  `--embedding-model` and `--rag-index`; RAG responses include citations and
  optional generated answers.
- JSONL text corpora are accepted directly by `cortex ai train` and `eval`.
- `cortex ai hf dataset --format text` for decoder training.
- `cortex ai hf model` prefers safetensors and downloads PyTorch weights only
  when no safetensors checkpoint exists.

## [3.2.4] - 2026-12-15

### Added

- Browser playground at `docs/playground/`: the compiler and VM run as
  WebAssembly, so visitors can edit and run CharCoal without installing
  anything. Includes Hello World, FizzBuzz, collections, classes, Arabic,
  HTTP fetch and canvas chart examples.
- Dual MIT / Apache-2.0 licensing with `LICENSE` and `LICENSE-APACHE`.
- First-screen README with a product tour, install commands, examples and a
  performance table.

### Fixed

- `for` loops are linear again: `Vm::index` no longer clones the whole
  list/dictionary per element, `Vm::set_index` updates in place, and
  `compile_for` caches the iterable length. 100k range/each loops now run in
  ~34/36 ms and 1M in ~341 ms (was 3.9 s/4.0 s and >30 s).
- `first`/`last` no longer clone the whole list.
- `web_fetch` handler arguments must be string function names; non-string
  values raise `CHC302` instead of being ignored.
- Deeply nested expressions now stop at a 64-level parser depth limit with
  `CHC002` instead of overflowing the stack. Found by the parser fuzzer.

### Added

- `web_post(url, body, ok[, err])` and
  `web_request(method, url, headers_json, body, timeout_ms, ok[, err])` cover
  GET/POST/PUT/PATCH/DELETE/HEAD, custom headers, request bodies, timeouts and
  response status/headers/body. `web_fetch` keeps its text/2xx-only contract.
- `scripts/bench-for.sh` and a CI `perf` job enforce for-loop budgets;
  `scripts/bench-index.sh` records the list-index and dictionary-lookup
  budgets.
- `workflow_dispatch` build-only release runs now execute a visible
  "Build-only summary" publish job instead of a skipped job.
- CI adds `cargo audit`; cross-platform CI runs native smoke tests on Linux
  x86_64, Windows and macOS x86_64, a QEMU arm64 Linux smoke test, and an
  arm64 macOS cross-build/architecture check. The 22-file `charcoal test`
  runner is exercised on every native leg.
- Loop tests cover `for each` over strings and dictionaries, break/continue,
  nested loops and a 1M-element loop; XSS tests cover script tags, `onerror`,
  quotes and Unicode.
- `install.sh` and `install.ps1` verify the archive `.sig` against
  `scripts/charcoal-signing.pub` (or `CHARCOAL_SIGNING_PUB` / `-SigningKey`)
  after SHA-256 verification.
- The parser and VM fuzz targets completed 1,000,000 runs each without a
  crash after the expression-depth fix.
- The generated web page carries a Content-Security-Policy meta tag
  (`default-src 'self'`, no objects, no base URL changes, WASM enabled).

### Changed

- Documented the Unicode-vs-legacy-cowsay width decision and the CORS
  behaviour; `web_fetch` is no longer GET-only. `web_render` remains raw HTML,
  so dynamic data must go through `html_escape`.

### Known limitations

- `scripts/bench-index.sh` currently reports `list index 1M ≈275 ms` (target
  100 ms) and `dict lookup 1M ≈378 ms` (target 300 ms). The remaining cost is
  VM loop overhead plus linear dictionary lookup; dictionary indexing is not
  yet a hash lookup.
- Async scheduling/suspension/cancellation, trusted package-registry keys,
  ≥80% coverage (current measured line coverage is 67.2%), and native macOS
  arm64 runtime smoke are still open; see the release/quality report.
- `cargo audit` reports unmaintained/unsound warnings (for example `lru`
  0.12.5 via `ratatui`), but no known vulnerabilities. `lru` is pinned by the
  current `ratatui` release.

## [3.2.3] - 2026-12-14

### Added

- `read_dir(path)` and `stat(path)` host functions, with sandbox confinement
  and symlink-escape rejection; `stat` returns `kind`, `size` and `mtime`.
- `display_width(text)` and `grapheme_count(text)` for terminal alignment and
  user-perceived characters (wide/emoji, combining marks, ZWJ/VS16, flags).
- `argv0()` and `process_name()` expose the invocation name, so one binary can
  behave as `cowsay` or `cowthink` through a symlink.
- The plain REPL handles `:help`, `:load <file>`, `:clear`, `:quit`, prints the
  value of a bare expression, and collects multi-line brace blocks.
- `scripts/e2e-p0.sh` and `scripts/bench-push.sh` cover the P0 paths; the web
  fetch e2e now has 12 checks and is part of CI.
- Source and text input strip a UTF-8 BOM and treat U+2028/U+2029 as line
  breaks (lexer, `lines`, `read_file`, `read_line`).
- Release CI now requires `CHARCOAL_SIGNING_KEY`, signs every artifact
  (archives and checksums) and fails clearly when the key is missing.
- Cross-platform CI runs `charcoal --version`, `check` and `run` on Linux,
  Windows and macOS in addition to the test suite.

### Changed

- `push(list, value)` and `pop(list)` mutate the list in place (amortized O(1))
  and return the same list, matching indexed assignment; fuel charges only the
  appended value. A 100,000-push loop now takes ~46 ms instead of quadratic
  time and no longer exhausts the default fuel budget at 16k pushes.
- `web_fetch(url, on_success, on_error)` checks HTTP status, resolves relative
  URLs, and surfaces network/CORS failures to the error handler; the 2-argument
  form remains supported.

### Fixed

- Package signature verification is covered end-to-end: with trusted keys,
  `pkg verify` rejects unsigned packages and tampered files; `pkg sign`,
  `pkg trust`, `pkg untrust` and `pkg keys` round-trip.
- Docs: exponent literals, `--sandbox`, Unicode/FS limits, and the new host
  functions are documented; stale "no exponent" notes removed.

## [3.2.2] - 2026-12-14

### Fixed

- `charcoal run --sandbox` now exists (previously only `CHARCOAL_SANDBOX_ROOT`
  worked); `--sandbox-root DIR` selects an explicit root. The default root is
  the project directory.
- The IDE `/api/token` endpoint validates the `Host` header and rejects
  `Sec-Fetch-Site: cross-site`, closing token theft through DNS rebinding.
- Every IDE `/api/*` route, including `/api/run`, rejects requests whose
  `Origin` is neither same-origin nor listed in `CHARCOAL_IDE_ORIGINS`, even
  when the request carries a valid token.
- The IDE timeout diagnostic now reports `انتهت مهلة التشغيل بعد 10 ثوانٍ`
  instead of the package-loading message.
- The release workflow warns when `CHARCOAL_SIGNING_KEY` is absent instead of
  silently skipping signing.

## [3.2.1] - 2026-12-14

### Security

- `charcoal new` rejects absolute paths and `..` traversal outside the target
  directory (H-01).
- `read_file`, `write_file` and `file_exists` honor `CHARCOAL_SANDBOX_ROOT` and
  reject `..`, absolute escapes and symlinks that leave the project root.
- The IDE API now requires a per-session `x-charcoal-token` on every `/api/*`
  route except `/api/health` and `/api/token`; CORS is opt-in through
  `CHARCOAL_IDE_ORIGINS` instead of a permissive switch.
- The IDE runs programs in a sandboxed child process with a 10 second timeout
  and `/api/run/stop`.
- Web storage grows dynamically up to 1 MiB instead of failing above 4 KiB.

### Added

- `SECURITY.md` with the threat model and reporting process.
- CI: secret scan (gitleaks), fuzz smoke (parser, VM) and SBOM jobs.

### Fixed

- CI is green again: the standalone `fuzz` workspace no longer pins stale
  `2.0.0` crate versions, fuzz smoke runs under the nightly toolchain that
  `cargo-fuzz` requires, the Windows sandbox-escape test builds a platform-safe
  path, and the macOS leg uses the Intel image to avoid the arm64 runner queue.
- Parser: a stray `}` inside an indented `match` arm could stall error
  recovery and exhaust memory (found by fuzz smoke); the match arm loops now
  guarantee forward progress.


## [3.2.0] - 2026-12-14

### Added

- **ASCII-LOGO app** (`examples/ascii_logo`): a CharCoal-only PNG/JPG to
  ASCII / Unicode blocks / Braille converter with `--width`, `--aspect`,
  `--chars`, `--threshold`, `--invert`, `--slogan` and `--out`; a one-line
  launcher, sample assets, tests, and deterministic archives with SHA-256.
- **TUI large header**: the Braille wordmark at >=90x32, `:logo` to reprint it,
  and `:header` / `F4` to toggle large/compact. The plain REPL prints a compact
  banner.
- **IDE welcome**: Braille wordmark, an About modal, and a logo button.
- **VS Code extension**: language client for `charcoal lsp`, `Show Logo`
  webview, run/check/restart commands, settings and a packaged `.vsix`.
- **Code-OSS branding kit** (`editors/vscode-oss`): idempotent
  `apply-branding.sh`, `build.sh`, platform icons and a trademark notice.
- `exit(code)` native; the process status reflects it and it cannot be caught.

### Fixed

- Standalone bundles now forward their program arguments to `args()`.

## 3.1.0 - 2026-12-14

### Added

- **Real web target.** `charcoal build main.coal --emit web` now produces a
  DOM/CSS website (`index.html`, `charcoal.wasm`, `app.coalc`) instead of a
  pixel canvas. Pages are semantic HTML styled with CSS and are interactive.
- Web runtime: `web_render`, `web_title`, `web_css`, `web_route`,
  `web_storage_get`/`web_storage_set`, `web_fetch` and `html_escape`.
- DOM events: `data-charcoal-on="click:fn"` (also `submit`, `input`, `change`,
  `keydown`) call CharCoal functions with a JSON payload; `__route__(path)`
  receives hash navigation.
- `web.toml` page metadata (`title`, `description`, `lang`, `dir`,
  `theme_color`, `background`), including RTL support.
- `charcoal-web` crate shared by the CLI and the IDE Studio build targets.
- `examples/site/` — a complete restaurant site (menu, reservation form,
  routing, localStorage).

### Changed

- The `web` framework template is a real page using the web API; `charcoal new
  --template web` also scaffolds `web.toml`.

### Docs

- `docs/WEB.md` documents the API, events, routing, metadata and limits.

## 3.0.2 - 2026-12-14

### Fixed

- Linux release binaries are built on Ubuntu 22.04 (glibc 2.35) instead of the
  rolling `ubuntu-latest`, so they run on older distributions. The 3.0.0 and
  3.0.1 Linux tarballs required GLIBC 2.43.

## 3.0.1 - 2026-12-14

### Fixed

- Templates `web`, `robotics` and `game` no longer reference packages removed
  in 2.0.0 (`web_headers`, `robot_pid`, `game_score`); `charcoal new` followed
  by `charcoal pkg update` works for every template. A CI test now scaffolds,
  updates and runs all six templates.
- `charcoal doctor` checks that every `charcoal.toml` dependency is installed
  and reports the missing ones with the `pkg update` hint instead of
  "all checks passed".
- `charcoal pkg install` with no names installs the manifest dependencies.

### Changed

- Behavior tests compare exactly (numbers within 1e-6) instead of substring
  matching, and the expected values are corrected (identity matrices, quoted
  JSON strings, accuracy, wheel turns).
- `repeat` and `repeat_text` enforce the documented `0..=1,000,000` count and
  report the result limit as `CHC301`.
- `replace_literal` returns the text unchanged for an empty `from` instead of
  inserting between characters.
- `file_exists` is true for directories as well as files.
- Docs: `repeat` cap, `replace_literal`, `json_string` (package function),
  `file_exists` and the `int(float("nan"))` wording.

### Migration

See [docs/MIGRATION.md](docs/MIGRATION.md) for the 2.0.0 catalog removals, the
3.0.0 graphics changes and the 3.0.1 fixes.

## 3.0.0 - 2026-12-13

### Added

- **Real 2D graphics engine** (`charcoal-graphics`): anti-aliased paths and
  shapes via `tiny-skia`, text shaping (Arabic and Latin) via `cosmic-text`,
  and PNG/JPEG decode/edit/save via `image`.
- 41 new canvas natives (190 total): `canvas_fill_circle`, `canvas_ellipse`,
  `canvas_round_rect`, `canvas_polygon`, `canvas_text`, `canvas_text_width`,
  `canvas_text_height`, transforms (`canvas_push`/`pop`/`translate`/`scale`/
  `rotate`), paths (`canvas_path_begin`/`move_to`/`line_to`/`quad_to`/
  `cubic_to`/`path_close`/`fill`/`stroke`), images (`canvas_image_load`/
  `from_base64`/`draw`/`draw_scaled`/`width`/`height`/`save`/`get`/`set`/
  `resize`/`grayscale`/`blur`/`crop`), presentation and input
  (`canvas_present`, `canvas_window_open`, `canvas_key_down`/`pressed`,
  `canvas_mouse_*`).
- Native window and input via `minifb`: `charcoal run --window FILE`.
- `chart` package (line/bar/scatter charts) and `ui` package (panel, label,
  button, slider, checkbox) — the catalog is now 38 packages / 364 functions.
- `examples/chart.coal` and `examples/ui.coal`.

### Changed

- The canvas is backed by the new engine: shapes are anti-aliased, text is
  shaped, and `canvas_get` returns the rendered pixels. `Vm::canvas()` now
  returns an owned snapshot (`Option<Canvas>`); `Vm::graphics()` exposes the
  engine.
- The WASM runtime embeds the engine (~5.3 MB) so the browser preview renders
  anti-aliased shapes, Arabic text and images.

## 2.1.0 - 2026-12-13

### Added

- Host I/O natives: `read_file`, `write_file`, `file_exists`, `env`, `args`,
  `sleep`. `Host` gains default implementations (filesystem, environment,
  arguments, thread sleep); the WASM host reports file I/O as unavailable and
  returns null/empty. `CHC311` reports host I/O failures.
- `charcoal run <file> <args...>` forwards program arguments to `args()`.
- `packages/behavior.tsv` plus a test that runs one behavior case for every
  catalog package.
- Templates: `charcoal framework` gains a `template` alias, `new --template`,
  and the descriptions call them templates.

## 2.0.0 - 2026-12-13

### Breaking

- The package catalog is curated: **106 -> 36 packages**. The 67 generated
  clones, the empty `std` package and the `http` stub are removed. The
  canonical package per category plus the packages with real extra functions
  (`ai_*`, `stats_correlation`/`moving`/`outlier`, `matrix_stats`/`transform`,
  `probability_dist`/`odds`/`sampling`) remain.

### Added

- `repeat(text, count)` native, usable in expressions while `repeat n times`
  remains a statement; `replace_literal(text, from, to)`.
- `charcoal run --fuel <n>` and `charcoal run --heap <bytes>` override the VM
  instruction and heap budgets (defaults 100000000 / 67108864).

### Fixed

- The `json` package no longer shadows `json_escape` with a broken regex;
  `json_string` works.
- `int(float("nan"))` and `int(float("inf"))` raise `CHC302` instead of returning 0.
- `text_basic_repeat` works (the `repeat` native now exists).

## 1.4.0 - 2026-12-13

### Added

- `canvas` graphics: 10 natives drawing into an RGBA framebuffer
  (`canvas_new`, `canvas_width`, `canvas_height`, `canvas_clear`,
  `canvas_pixel`, `canvas_get`, `canvas_line`, `canvas_rect`,
  `canvas_fill_rect`, `canvas_circle`).
- WASM exports `charcoal_canvas_ptr`, `charcoal_canvas_len`,
  `charcoal_canvas_width` and `charcoal_canvas_height`; the web build renders
  the framebuffer into `<canvas>`.
- `examples/gui_mandelbrot.coal` and `docs/CANVAS.md`.

## 1.3.0 - 2026-12-13

### Added

- AI guide (`docs/AI_GUIDE.md`) and self-contained runnable examples
  `examples/ml_linear.coal` and `examples/ml_knn.coal`.
- Purpose-specific package functions: `stats_correlation_{covariance,pearson,ranks,spearman}`,
  `stats_moving_{sma,ema}`, `stats_outlier_{quartiles,iqr_bounds,outliers,zscore_outliers}`,
  `matrix_stats_{sum,mean,row_sums,col_sums,trace}`,
  `matrix_transform_{rotation,scaling,translation,apply}`,
  `probability_basic_expected`, `probability_dist_{erf,normal_cdf,binomial_pmf,binomial_cdf}`,
  `probability_odds_{from_odds,log_odds}` and
  `probability_sampling_{shuffle,sample,weighted_choice}`. The affected
  packages are versioned 0.2.0.
- `scripts/gen_packages.py` supports per-package extras and never overwrites the
  hand-written `ai_*` packages.
- CLI regression tests for the new matrix/statistics/probability functions and
  for the ML examples.
- `read_line()` native, the expression form of the `input` statement.
- `charcoal_push_input` wasm export and a queued-input host, so browser
  programs can use `read_line()` and `input`.
- `pkg install` accepts multiple package names; `pkg list` works outside a
  project.

### Fixed

- `charcoal run main.coal` now finds the enclosing project when the file is a
  bare relative name, so `use` imports resolve (`find_root` no longer returns
  an empty root for a file with no directory component).
- The README documents the cooperative scheduler, memory limits, signed
  registries and the AI packages; the specification lists 131 natives.
- The parser always advances after a diagnostic, so a stray `}` or a reserved
  word in a name position no longer loops or exhausts memory.
- Keywords are valid member names after `.` and `at` is a valid function name,
  so `p.at()` works.
- `charcoal build` expands `use` imports for multi-file projects.
- Project `run` uses the stdin host, so `input` and `read_line()` work with
  `charcoal run` and `charcoal run main.coal`.
- `now_ms()`/`now_s()` return 0 on wasm32 instead of panicking.
- `clamp_num` preserves integers; `*` repeats strings (`"ab" * 3`).
- `input` no longer exhausts memory in a parameter position and is usable as
  a parameter name and expression identifier.
- `pad_left`/`pad_right` accept the documented optional fill argument.
- `snake`/`kebab`/`slug` split camelCase boundaries (`helloWorld` ->
  `hello_world`).

## 1.2.0 - 2026-12-13

### Added

- Cooperative async scheduler: `async func` calls create tasks with their own
  frames and operand stacks, `await` suspends and resumes them, and errors are
  delivered as rejected futures at `await`. `pending()` and `cancel(future)`
  expose never-completing futures and cancellation (`CHC308`); an unresolvable
  wait is `CHC309`.
- A byte-based heap cap (64 MiB by default, `CHC310`) and native-work fuel
  charging based on argument and result sizes.
- Signed registries: `<index>.sig` and per-entry package signatures are
  verified automatically when `trusted_keys` is configured; the installer
  records `packages/<name>.coal.sig`, and `file://` registries are supported.

### Changed

- Async semantics are no longer eager: calling an async function returns a
  pending future immediately. Tasks queued without `await` are drained after
  `main` returns, and a rejected future that is never awaited raises `CHC307`
  when the program ends.
- The default fuel budget is 100,000,000 so native-work charging does not
  reject existing programs; GC also runs when live bytes reach half the heap
  cap, so garbage does not trigger `CHC310`.

### Fixed

- `file://` registry URLs resolve relative package paths with platform-native
  separators, including Windows drive paths.

## 1.1.0 - 2026-12-13

### Added

- `pass` as an explicit no-op statement.
- Numeric literals: decimal exponents (`1e3`, `1.5e-2`), `0x`/`0b`/`0o`
  prefixes, and `_` digit separators.
- Closures: functions may be nested and capture enclosing locals by reference
  (shared cells), enabling counters, rebinding and self-recursion at any depth.
- Static undefined-name diagnostics: names that are neither defined in the
  program nor provided by the standard library are reported as `CHC003` before
  execution, so `charcoal check` catches `show missing` without running it.
- `match` statements with literal patterns, an optional `else`/`_` arm, and
  both brace and indentation syntax. The subject is evaluated once and the
  first matching arm runs.
- DAP conditional breakpoints, hit conditions and logpoints.
- DAP expression evaluation for globals, `local_N` slots, literals, arithmetic,
  comparisons and boolean operators; `setVariable` edits globals and local
  slots.
- Real DAP `stepIn`/`stepOut` frame stepping and `pause` while a program is
  running.
- The bundled VS Code extension registers the `charcoal` debug type and launches
  `charcoal dap`.
- LSP quick fix that inserts a missing closing `}`.
- Self-contained release packages for Linux x86_64/arm64, macOS Intel/Apple
  Silicon and Windows x64, with `.tar.gz`/`.zip` assets, SHA-256 checksums,
  installers, uninstallers and an explicit add-to-PATH option. The packaged
  binaries need no Rust, Node, Python or other language runtime.

### Changed

- The five `ai_*` packages are now real, distinct modules instead of copies of
  one vector helper: `ai_vector` (elementwise ops, norms, distances,
  similarity), `ai_linear` (closed-form least squares and gradient descent),
  `ai_knn` (k-nearest-neighbours with majority vote), `ai_metrics`
  (accuracy, precision, recall, F1, confusion matrix, MSE/MAE/RMSE/R²) and
  `ai_nlp` (tokenisation, word counts, bag-of-words, cosine and Jaccard
  similarity). Package versions move to `0.2.0` and catalog descriptions match
  the new behaviour.
- The `ai` framework scaffold now demonstrates a linear-regression fit and a
  k-NN classification instead of only a dot product, and installs `ai_linear`
  and `ai_knn` alongside `ai_vector` and `ai_metrics`.
- `test`, `property` and `lambda` are no longer reserved keywords. They were
  lexed but never implemented, and now parse as ordinary identifiers.

### Fixed

- Cross-platform paths: project roots, test-runner output, DAP breakpoint
  matching and conformance newlines now behave consistently on macOS and
  Windows.
- The Android scaffold test no longer runs Gradle, and the release workflow
  publishes assets without requiring a local checkout.
- `charcoal pkg list | head` and other early-closed pipes exit quietly instead of panicking.
- Implicit function and main returns no longer map to the last source line, so
  breakpoints, logpoints and stepping do not fire a second time at function or
  loop exit.
- DAP stack traces are ordered top frame first.

## 1.0.0 - 2026-12-11

### Fixed

- Exception payloads are now GC roots, preventing use-after-free/type confusion
  when a collection runs between `throw` and `catch`.
- CRLF source files lex correctly.
- Deserialized `.coalc` modules are verified before VM execution.
- `hex_decode` no longer panics on multibyte input with an odd character count.
- Functions and classes inside top-level control-flow blocks are rejected with
  `CHC204` instead of being silently dropped.
- `json_stringify` has a nesting guard instead of unbounded recursion.
- The verifier checks `arity <= locals`, `main.arity == 0`, global and property
  constants, and a final `Return`.
- `parse([])` no longer panics.
- The verifier now uses a control-flow worklist, checks every reachable edge,
  rejects inconsistent stack/handler states, validates `TryBegin`/`TryEnd`
  pairing, tracks each handler's stack depth, and guards `TryEnd` in the VM by
  frame index.
- `compile()` rejects duplicate function and method prototypes without relying
  on the resolver.
- Dictionary `for` loops now iterate keys; list and string loops still iterate
  elements and scalars.
- Lists and dictionaries compare structurally with a cycle guard; mixed
  number/string sorting is rejected.
- `not` now binds below comparisons (`not a == b` means `not (a == b)`).
- Missing `}` and invalid `set` targets are parser errors.
- Multi-line list/dictionary literals, call arguments and parenthesized
  expressions are accepted.
- `input` reads real stdin in CLI file runs and standalone builds; REPL/TUI
  evaluation stays capture-based to avoid owning the terminal.
- `repeat` requires a non-negative integer count.
- Chained comparisons evaluate each operand once and short-circuit.
- Duplicate dictionary-literal keys keep the first position and last value.
- Dictionary index assignment accepts non-integer keys (`d["x"] = value`).
- `gcd`/`lcm` reject `i64::MIN` instead of panicking; `random_int` handles the
  full integer range; shifts reject counts outside `0..=63`.
- `base64_decode` rejects a lone trailing character instead of emitting a
  bogus NUL byte.
- `split`, `chars`, `lines`, `words`, `join`, `concat`, `flatten` and `chunk`
  enforce collection/text limits before allocating; `for` over a huge string is
  rejected before allocating per-character objects.
- `upper`, `lower`, `capitalize`, `title`, `camel`, `snake`, `kebab`, `slug`,
  `format`, `replace` and `str` enforce the 64 MiB text limit.
- Package lockfile checksums use BLAKE3 instead of FNV-1a.
- `charcoal pkg verify` re-hashes installed packages and rejects tampering or a
  stale lockfile.
- `charcoal pkg update` and `verify` reject a manifest version that is not in
  the catalog, and `update` validates every dependency before writing any file.
- Manifests reject dependency/plugin names with path separators or `..`, and
  plugin paths must stay inside the project.
- Package install/update/verify/remove reject a `packages/` directory or package
  file that canonicalizes outside the project.
- `pkg install`/`remove` validate the prospective dependency set before writing,
  so a bad existing dependency cannot leave a partial install.
- `charcoal new` escapes the project name in the generated greeting, so a name
  containing quotes or newlines cannot inject source lines.
- `use` imports reject parent-directory, absolute and symlink-escaping paths.
- Project entry files and `charcoal.toml` must canonicalize inside the project
  root; symlinked manifests or entries that escape are rejected.
- `charcoal test` and `Project::tests` skip symlinked test files, so discovery
  cannot execute code outside the project.
- IDE's file API rejects absolute paths and symlinks that leave the project.
- `await` in a synchronous function is rejected; top-level and async-function
  `await` remain valid.
- The VM enforces heap-object and string-size budgets; padding and repeat
  helpers bound their result sizes.
- `parse([])` and malformed-bytecode fuzz smoke cases are covered.

### Added

- `docs/CHARCOAL_1_0_AUDIT.md`, `docs/CHARCOAL_1_0_ROADMAP.md` and
  `docs/LANGUAGE_SPECIFICATION.md`.
- Regression, GC-cycle, conformance and bytecode fuzz smoke tests; workspace
  total is 165 passing tests.
- `cargo-fuzz` targets for deserialization, verification and VM execution, plus
  Windows/macOS CI jobs.
- Deterministic arithmetic property tests, manifest traversal tests and CLI
  package/plugin round-trip tests.
- `scripts/bench.py` microbenchmark suite with a checked-in baseline and a
  1.5x regression gate, including a module-loading case.
- Installation, getting-started, language, stdlib, CLI, packaging, runtime,
  bytecode, security and contribution guides under `docs/`.
- IDE binds to `127.0.0.1` by default; `CHARCOAL_IDE_HOST` opts into another
  interface.
- `charcoal version [--json]` reports the CLI and bytecode format versions;
  installation docs include an upgrade procedure.
- Syntax highlighting for `.coal` files in VS Code, Neovim/Vim and Sublime
  Text under `editors/`.
- `charcoal lsp` language server: compiler diagnostics, completion, go to
  definition, hover, references and rename over stdio, including imported
  modules; references skip strings and comments.
- IDE rejects cross-origin API requests by default and reports bind/serve
  failures instead of panicking; `CHARCOAL_IDE_CORS=1` restores permissive
  CORS for local frontend development.
- `charcoal fmt [--check]` normalizes line endings, trailing whitespace and the
  final newline without changing the AST; `charcoal lint [--json]` reports
  compiler and style issues.
- `charcoal debug` breakpoint debugger with line stepping, backtrace and
  global/local/stack inspection; the VM exposes a debug hook and snapshots.
- Manifests validate Semantic Versioning; framework metadata is checked too.
- Documented the versioning policy and the future package registry protocol.
- Added a tag-driven release workflow, platform-specific asset names, and
  checksum-verifying install/uninstall scripts.
- Added `charcoal keygen`, `charcoal sign` and `charcoal verify` for Ed25519
  signatures with BLAKE3 checksums and optional public-key pinning.
- Package installation rejects top-level function/class collisions, and the
  bundled catalog is tested for duplicate exports.
- Added a token-level formatter round-trip test, closing the P1 lexer/parser
  round-trip item.
- The language server now serves document formatting from the shared
  whitespace-only formatter.
- `charcoal test` accepts `--filter` and `--json` for CI-friendly test runs.
- The language server now publishes semantic tokens for keywords, names,
  literals and operators, with UTF-16 lengths.
- The language server offers a `source.fixAll` formatting code action.
- Added `charcoal doctor [--json]` for project and installation diagnostics.
- `charcoal pkg list/search/info` accept `--json` for tooling and IDE.
- Added package signing and a trusted key ring: `pkg sign`, `pkg trust`,
  `pkg untrust`, `pkg keys`, and signature enforcement in `pkg verify`/`doctor`.
- The language server now offers `source.organizeImports` for leading `use`
  blocks.
- `charcoal pkg verify --json` reports package and signature counts for CI.
- `charcoal lint --fix` applies whitespace-only formatting before reporting.
- The language server publishes style warnings (CHC900–CHC903) and offers a
  quick fix for fixable style diagnostics.
- `charcoal test` supports `--list` and `--fail-fast`.
- Added `charcoal dap`, a Debug Adapter Protocol server with launch,
  per-file breakpoints, stepping, stack traces, scopes, variables and global
  evaluation.
- Added remote package registry installs: `pkg install --registry URL
  [--version X]` or `CHARCOAL_REGISTRY`, with index format validation, BLAKE3
  checksum verification and the existing namespace/path checks.
- IDE packaging now uses `npm ci`, includes `charcoal-lsp` and docs, writes
  a deterministic archive and a SHA-256 checksum.

## 0.1.0 — M1b development snapshot

- Native lexer, parser, resolver, bytecode compiler, verifier and stack VM.
- Classes, inheritance, `me`, `init`, exceptions and eager async/await basics.
- Core standard library, 106 packages, CLI, REPL/TUI and IDE.
