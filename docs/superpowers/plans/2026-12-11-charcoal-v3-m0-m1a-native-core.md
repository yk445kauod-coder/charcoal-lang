# CharCoal 3.0 M0–M1a Native Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bootstrap the Rust workspace and ship a real native vertical slice of CharCoal 3.0: source maps, lexer, parser, resolver, bytecode compiler, verifier, GC-backed VM, core stdlib, CLI, standalone bytecode bundle, and a conformance harness.

**Architecture:** One Rust workspace with focused crates. Source flows `charcoal-syntax` → `charcoal-semantic` → `charcoal-bytecode` → `charcoal-vm`; `charcoal-std` registers native functions, `charcoal-runtime` is the host facade, and `charcoal-cli` exposes `charcoal` and `charcoalc`. Bytecode is stack-based, verified before execution, and portable. M1a deliberately excludes classes, async, and package imports; the M1b plan adds them and completes the 300-test M1 gate.

**Tech Stack:** Rust stable, edition 2024, `serde`/`serde_json`, `clap`, `assert_cmd`, `predicates`, `cargo-fuzz` (optional job), GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-11-charcoal-v3-design.md`

## Global Constraints

- Rust edition 2024, `rust-version = "1.85"`; MSRV enforced in CI.
- `#![forbid(unsafe_code)]` in every crate. M1a has no FFI crate code.
- No Python at runtime; the existing Python tree is an oracle only.
- Every diagnostic has a stable code, `message_en`, `message_ar`, `span`, and optional hint.
- `.coalc` is deterministic, little-endian, host-independent, and verified before execution.
- Public APIs and diagnostics are bilingual; internal crate docs may be English-only.
- Permissive dependencies only; `cargo deny` and `cargo audit` run in CI.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` must pass.
- One commit per task, with the task's tests included.

## Review Focus

These are the failure modes most likely to bite a real user and are not fully implied by the feature list. Each line has a test in the owning task.

1. **Arabic and other UTF-8 text** in strings and identifiers must round-trip without panic or byte-slicing corruption. (Tasks 4, 5, 14)
2. **Mixed tabs/spaces and malformed indentation** must produce a deterministic `CHC001`-family diagnostic, never a hang or panic. (Tasks 4, 6)
3. **Integer overflow and division by zero** must produce a defined runtime error, never a Rust panic. (Tasks 12, 20)
4. **Malformed bytecode** (bad jump, stack underflow, bad local index) must be rejected by the verifier; the VM must never execute it. (Tasks 8, 12)
5. **Very deep recursion and missing host input** must produce a language error or defined fallback, not a process abort. (Tasks 13, 15)

---

### Task 1: Workspace bootstrap and CI

**Files:**
- Create: `Cargo.toml`
- Create: `rust-toolchain.toml`
- Create: `rustfmt.toml`
- Create: `deny.toml`
- Create: `.gitignore`
- Create: `.github/workflows/ci.yml`
- Create: `crates/charcoal-syntax/Cargo.toml`, `crates/charcoal-syntax/src/lib.rs`
- Create: `crates/charcoal-semantic/Cargo.toml`, `crates/charcoal-semantic/src/lib.rs`
- Create: `crates/charcoal-bytecode/Cargo.toml`, `crates/charcoal-bytecode/src/lib.rs`
- Create: `crates/charcoal-vm/Cargo.toml`, `crates/charcoal-vm/src/lib.rs`
- Create: `crates/charcoal-std/Cargo.toml`, `crates/charcoal-std/src/lib.rs`
- Create: `crates/charcoal-runtime/Cargo.toml`, `crates/charcoal-runtime/src/lib.rs`
- Create: `crates/charcoal-engine/Cargo.toml`, `crates/charcoal-engine/src/lib.rs`
- Create: `crates/charcoal-pkg/Cargo.toml`, `crates/charcoal-pkg/src/lib.rs`
- Create: `crates/charcoal-cli/Cargo.toml`, `crates/charcoal-cli/src/lib.rs`
- Create: `crates/charcoal-wasm/Cargo.toml`, `crates/charcoal-wasm/src/lib.rs`
- Create: `crates/charcoal-robotics/Cargo.toml`, `crates/charcoal-robotics/src/lib.rs`
- Create: `crates/charcoal-ffi/Cargo.toml`, `crates/charcoal-ffi/src/lib.rs`
- Create: `crates/charcoal-conformance/Cargo.toml`, `crates/charcoal-conformance/src/lib.rs`
- Test: `crates/charcoal-syntax/tests/smoke.rs`

**Interfaces:**
- Produces: workspace members and a single public smoke function `charcoal_syntax::version() -> &'static str`.

- [ ] **Step 1: Write the failing smoke test**

```rust
// crates/charcoal-syntax/tests/smoke.rs
#[test]
fn workspace_builds() {
    assert_eq!(charcoal_syntax::version(), env!("CARGO_PKG_VERSION"));
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p charcoal-syntax --test smoke`
Expected: FAIL because `charcoal_syntax::version` does not exist.

- [ ] **Step 3: Create the workspace and crate skeletons**

Root `Cargo.toml` uses `[workspace] resolver = "3"` and lists all crates. Each crate manifest uses `edition = "2024"`, `rust-version = "1.85"`, and `license = "MIT OR Apache-2.0"`. Add `pub fn version() -> &'static str { env!("CARGO_PKG_VERSION") }` in `charcoal-syntax/src/lib.rs`. Empty crates expose no public items.

Dependency direction: `charcoal-semantic`/`charcoal-bytecode` depend on `charcoal-syntax`; `charcoal-bytecode` also uses `blake3`; `charcoal-vm` depends on `charcoal-syntax` and `charcoal-bytecode`; `charcoal-std` depends on `charcoal-vm`; `charcoal-runtime` depends on `charcoal-syntax`, `charcoal-semantic`, `charcoal-bytecode`, `charcoal-vm`, and `charcoal-std`; `charcoal-cli` and `charcoal-conformance` depend on `charcoal-runtime`; `charcoal-syntax` uses `serde` with derive and dev-dep `serde_json`; `charcoal-conformance` dev-dep `tempfile`; `charcoal-cli` dev-deps `assert_cmd`, `predicates`, and `tempfile`. Each crate's `lib.rs` re-exports its public API.

CI runs `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo deny check`.

- [ ] **Step 4: Run the checks**

Run: `cargo test -p charcoal-syntax --test smoke && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml rust-toolchain.toml rustfmt.toml deny.toml .gitignore .github crates
git commit -m "chore: bootstrap CharCoal 3.0 Rust workspace"
```

---

### Task 2: Spec skeleton, decisions log, and conformance case format

**Files:**
- Create: `spec/grammar.ebnf`
- Create: `spec/semantics.md`
- Create: `spec/bytecode.md`
- Create: `spec/diagnostics.md`
- Create: `spec/decisions.md`
- Create: `crates/charcoal-conformance/src/case.rs`
- Create: `crates/charcoal-conformance/src/lib.rs`
- Test: `crates/charcoal-conformance/tests/case_loader.rs`

**Interfaces:**
- Produces:

```rust
pub struct Case {
    pub name: String,
    pub source: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}
pub fn load_cases(root: &std::path::Path) -> Result<Vec<Case>, CaseError>;
```

- [ ] **Step 1: Write the failing loader test**

```rust
#[test]
fn loads_a_case_directory() {
    let dir = tempfile::tempdir().unwrap();
    let case = dir.path().join("hello");
    std::fs::create_dir(&case).unwrap();
    std::fs::write(case.join("main.coal"), "show 1\n").unwrap();
    std::fs::write(case.join("stdout.txt"), "1\n").unwrap();
    std::fs::write(case.join("stderr.txt"), "").unwrap();
    std::fs::write(case.join("exit.txt"), "0\n").unwrap();
    let cases = charcoal_conformance::load_cases(dir.path()).unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].name, "hello");
    assert_eq!(cases[0].exit_code, 0);
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p charcoal-conformance --test case_loader`
Expected: FAIL because `load_cases` does not exist.

- [ ] **Step 3: Implement the loader and write the spec skeleton**

`CaseError` is an enum with `Io(std::io::Error)`, `Missing(&'static str)`, and `BadExit(String)`. `load_cases` reads immediate subdirectories, requires `main.coal`, `stdout.txt`, `stderr.txt`, `exit.txt`, and sorts by name.

`spec/grammar.ebnf` starts with this M1a grammar and marks later productions as reserved:

```ebnf
program    := statement*
statement  := assignment | show_stmt | if_stmt | repeat_stmt | while_stmt
            | for_stmt | func_decl | return_stmt | break_stmt | continue_stmt
            | input_stmt | expr_stmt
assignment := IDENT "=" expr
show_stmt  := "show" expr
input_stmt := "input" IDENT
if_stmt    := "if" expr ":" block ("elif" expr ":" block)* ("else" ":" block)?
repeat_stmt:= "repeat" expr ":" block
while_stmt := "while" expr ":" block
for_stmt   := "for" IDENT "in" expr ":" block
func_decl  := "func" IDENT IDENT* ":" block
return_stmt:= "return" expr?
block      := NEWLINE INDENT statement+ DEDENT | statement
expr       := logic
logic      := comparison (("and" | "or") comparison)*
comparison := sum (("==" | "!=" | "<" | "<=" | ">" | ">=") sum)*
sum        := product (("+" | "-") product)*
product    := unary (("*" | "/" | "//" | "%") unary)*
unary      := ("-" | "not") unary | power
power      := postfix ("**" unary)?
postfix    := atom ("." IDENT | "[" expr "]" | "(" expr* ")")*
atom       := INT | FLOAT | STRING | IDENT | "true" | "false" | "null"
            | "(" expr ")" | "[" (expr ("," expr)*)? "]"
            | "{" (expr ":" expr ("," expr ":" expr)*)? "}"
```

`spec/semantics.md` defines values, truthiness (`false`, `null`, `0`, `0.0`, `""`, empty list, empty dict are false), i64 checked overflow, f64 IEEE-754, UTF-8 strings indexed by Unicode scalar values, and left-to-right evaluation. `spec/bytecode.md` defines the container and stack rules. `spec/diagnostics.md` lists `CHC001`–`CHC005` and reserves `CHC2xx`/`CHC3xx`. `spec/decisions.md` records the Rust-core decision and the M1a scope.

- [ ] **Step 4: Run the loader test and check the spec files exist**

Run: `cargo test -p charcoal-conformance --test case_loader && test -f spec/grammar.ebnf && test -f spec/bytecode.md`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add spec crates/charcoal-conformance
git commit -m "docs: add CharCoal 3.0 spec skeleton and conformance case format"
```

---

### Task 3: Source map and bilingual diagnostics

**Files:**
- Create: `crates/charcoal-syntax/src/source.rs`
- Create: `crates/charcoal-syntax/src/diagnostic.rs`
- Modify: `crates/charcoal-syntax/src/lib.rs`
- Test: `crates/charcoal-syntax/tests/diagnostics.rs`

**Interfaces:**
- Produces:

```rust
pub type SourceId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub source: SourceId, pub start: u32, pub end: u32 }

pub struct SourceFile { pub id: SourceId, pub name: String, pub text: String }
pub struct SourceMap { /* private */ }
impl SourceMap {
    pub fn new() -> Self;
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> SourceId;
    pub fn file(&self, id: SourceId) -> &SourceFile;
    pub fn line_col(&self, span: Span) -> (u32, u32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Severity { Error, Warning }

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub message_en: String,
    pub message_ar: String,
    pub span: Span,
    pub hint: Option<String>,
}
```

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn line_col_is_one_based() {
    let mut map = SourceMap::new();
    let id = map.add("a.coal", "show 1\nshow 2\n");
    let span = Span { source: id, start: 11, end: 15 };
    assert_eq!(map.line_col(span), (2, 3));
}

#[test]
fn diagnostic_serializes_bilingual_fields() {
    let d = Diagnostic {
        code: "CHC001", severity: Severity::Error,
        message_en: "bad token".into(), message_ar: "رمز غير صالح".into(),
        span: Span { source: 0, start: 0, end: 1 }, hint: None,
    };
    let json = serde_json::to_string(&d).unwrap();
    assert!(json.contains("message_en"));
    assert!(json.contains("message_ar"));
    assert!(json.contains("CHC001"));
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-syntax --test diagnostics`
Expected: FAIL because the types do not exist.

- [ ] **Step 3: Implement the source map and diagnostic types**

`line_col` counts Unicode scalar values from the line start, not bytes. Clamp an end past EOF to the file length. Derive `Serialize` for `Span` as well.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-syntax --test diagnostics`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-syntax
git commit -m "feat(syntax): add source map and bilingual diagnostics"
```

---

### Task 4: Token model and indentation-aware lexer

**Files:**
- Create: `crates/charcoal-syntax/src/token.rs`
- Create: `crates/charcoal-syntax/src/lexer.rs`
- Modify: `crates/charcoal-syntax/src/lib.rs`
- Test: `crates/charcoal-syntax/tests/lexer.rs`

**Interfaces:**
- Produces:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyword {
    Show, If, Elif, Else, Repeat, While, For, In, Func, Return,
    Break, Continue, True, False, Null, And, Or, Not, Use, Input,
    Class, Inherit, Async, Await, Try, Catch, Test, Property, Lambda, Pass,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op { Plus, Minus, Star, Slash, FloorDiv, Percent, Power, EqEq, NotEq,
    Lt, Le, Gt, Ge, Assign, Colon, Comma, Dot, LParen, RParen,
    LBracket, RBracket, LBrace, RBrace, Pipe, Amp }
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Int(i64), Float(f64), Str(String), Ident(String),
    Keyword(Keyword), Op(Op), Newline, Indent, Dedent, Eof,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Token { pub kind: TokenKind, pub span: Span }
pub struct LexOutput { pub tokens: Vec<Token>, pub diagnostics: Vec<Diagnostic> }
pub fn lex(source: &str, source_id: SourceId) -> LexOutput;
```

- [ ] **Step 1: Write failing lexer tests**

```rust
#[test]
fn lexes_show_and_arithmetic() {
    let out = lex("show 1 + 2\n", 0);
    let kinds: Vec<_> = out.tokens.iter().map(|t| t.kind.clone()).collect();
    assert_eq!(kinds, vec![
        TokenKind::Keyword(Keyword::Show), TokenKind::Int(1),
        TokenKind::Op(Op::Plus), TokenKind::Int(2),
        TokenKind::Newline, TokenKind::Eof,
    ]);
    assert!(out.diagnostics.is_empty());
}

#[test]
fn emits_indent_and_dedent() {
    let out = lex("if true:\n  show 1\nshow 2\n", 0);
    assert!(out.tokens.iter().any(|t| t.kind == TokenKind::Indent));
    assert!(out.tokens.iter().any(|t| t.kind == TokenKind::Dedent));
}

#[test]
fn keeps_arabic_strings() {
    let out = lex("show \"مرحبا يا يوسف\"\n", 0);
    assert!(out.tokens.iter().any(|t| t.kind == TokenKind::Str("مرحبا يا يوسف".into())));
}

#[test]
fn reports_unterminated_string() {
    let out = lex("show \"oops\n", 0);
    assert_eq!(out.diagnostics[0].code, "CHC001");
}

#[test]
fn mixed_tabs_and_spaces_report_chc001() {
    let out = lex("if true:\n\t show 1\n", 0);
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC001"));
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-syntax --test lexer`
Expected: FAIL because `lex` does not exist.

- [ ] **Step 3: Implement the lexer**

Rules: `#` comments to end of line; blank/comment-only lines do not emit `NEWLINE`; indentation is spaces or tabs with a fixed tab width of 4; mixed tab/space ambiguity emits `CHC001` and uses the visual width; strings support `\n`, `\t`, `\\`, `\"`; unterminated string reports `CHC001` and consumes to end of line; unknown characters report `CHC001` and skip one scalar. Keyword lookup is exact and case-sensitive. Do not add fuzzy repair in this task.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-syntax --test lexer`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-syntax
git commit -m "feat(syntax): add indentation-aware lexer"
```

---

### Task 5: AST and expression parser

**Files:**
- Create: `crates/charcoal-syntax/src/ast.rs`
- Create: `crates/charcoal-syntax/src/parser.rs`
- Modify: `crates/charcoal-syntax/src/lib.rs`
- Test: `crates/charcoal-syntax/tests/parser_expr.rs`

**Interfaces:**
- Produces:

```rust
pub struct Program { pub statements: Vec<Stmt> }
pub struct Block { pub statements: Vec<Stmt> }

pub enum Stmt {
    Assign { target: Expr, value: Expr, span: Span },
    Show { value: Expr, span: Span },
    If { branches: Vec<(Expr, Block)>, else_body: Option<Block>, span: Span },
    Repeat { count: Expr, body: Block, span: Span },
    While { condition: Expr, body: Block, span: Span },
    For { name: String, iterable: Expr, body: Block, span: Span },
    Func { name: String, params: Vec<String>, body: Block, is_async: bool, span: Span },
    Return { value: Option<Expr>, span: Span },
    Break { span: Span },
    Continue { span: Span },
    Input { name: String, span: Span },
    Expr { expr: Expr, span: Span },
}

pub enum Expr {
    Int(i64), Float(f64), Str(String), Bool(bool), Null,
    Ident(String),
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    Unary { op: UnaryOp, operand: Box<Expr>, span: Span },
    Binary { op: BinaryOp, left: Box<Expr>, right: Box<Expr>, span: Span },
    Call { callee: Box<Expr>, args: Vec<Expr>, span: Span },
    Member { object: Box<Expr>, name: String, span: Span },
    Index { object: Box<Expr>, index: Box<Expr>, span: Span },
}
pub enum UnaryOp { Neg, Not }
pub enum BinaryOp { Add, Sub, Mul, Div, FloorDiv, Mod, Pow, Eq, Ne, Lt, Le, Gt, Ge, And, Or }

pub struct ParseOutput { pub program: Program, pub diagnostics: Vec<Diagnostic> }
pub fn parse(tokens: Vec<Token>, source_id: SourceId) -> ParseOutput;
```

- [ ] **Step 1: Write failing parser tests**

```rust
#[test]
fn multiplication_binds_tighter_than_addition() {
    let out = parse(lex("show 1 + 2 * 3\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
    let Stmt::Show { value, .. } = &out.program.statements[0] else { panic!() };
    let Expr::Binary { op: BinaryOp::Add, right, .. } = value else { panic!() };
    assert!(matches!(**right, Expr::Binary { op: BinaryOp::Mul, .. }));
}

#[test]
fn parses_calls_indexes_and_members() {
    let out = parse(lex("show a.b[0](1, 2)\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
    assert!(matches!(&out.program.statements[0], Stmt::Show { .. }));
}

#[test]
fn parses_list_and_dict_literals() {
    let out = parse(lex("show [1, 2, {\"a\": 3}]\n", 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-syntax --test parser_expr`
Expected: FAIL because `parse` does not exist.

- [ ] **Step 3: Implement the expression parser**

Use recursive descent with the grammar in Task 2. `and`/`or` are left-associative; `**` is right-associative; postfix loops handle `.name`, `[expr]`, and `(args)`. Record spans from the first to the last consumed token. A missing expression emits `CHC002` with the current token's span and recovers by returning `Expr::Null`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-syntax --test parser_expr`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-syntax
git commit -m "feat(syntax): add AST and expression parser"
```

---

### Task 6: Statement parser and error recovery

**Files:**
- Modify: `crates/charcoal-syntax/src/parser.rs`
- Test: `crates/charcoal-syntax/tests/parser_stmt.rs`

**Interfaces:**
- Consumes: `Stmt`, `Expr`, `parse`.
- Produces: the same `parse(tokens, source_id) -> ParseOutput` with all M1a statements.

- [ ] **Step 1: Write failing statement tests**

```rust
#[test]
fn parses_if_elif_else_and_blocks() {
    let src = "if x:\n  show 1\nelif y:\n  show 2\nelse:\n  show 3\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
    let Stmt::If { branches, else_body, .. } = &out.program.statements[0] else { panic!() };
    assert_eq!(branches.len(), 2);
    assert!(else_body.is_some());
}

#[test]
fn parses_loops_functions_and_input() {
    let src = "repeat 3:\n  show 1\nwhile true:\n  break\nfor i in [1,2]:\n  continue\nfunc add a b:\n  return a + b\ninput name\n";
    let out = parse(lex(src, 0).tokens, 0);
    assert!(out.diagnostics.is_empty());
    assert_eq!(out.program.statements.len(), 5);
    assert!(matches!(out.program.statements[4], Stmt::Input { .. }));
}

#[test]
fn recovers_after_a_bad_statement() {
    let out = parse(lex("show 1\nshow )\nshow 3\n", 0).tokens, 0);
    assert!(!out.diagnostics.is_empty());
    assert_eq!(out.program.statements.len(), 3);
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-syntax --test parser_stmt`
Expected: FAIL because statement parsing is missing.

- [ ] **Step 3: Implement statement parsing and recovery**

`parse_statement` dispatches on keywords and identifiers. `parse_block` accepts either `NEWLINE INDENT ... DEDENT` or a single statement after `:`. On an unexpected token, emit `CHC002`, skip to the next `NEWLINE`, and continue. `return` at end of line produces `None`. `func` consumes an identifier and zero or more parameter identifiers before `:`. `input` consumes one identifier and produces `Stmt::Input`. `async` is reserved and emits `CHC002` with "async is part of M1b" in M1a.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-syntax --test parser_stmt`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-syntax
git commit -m "feat(syntax): parse statements and recover from errors"
```

---

### Task 7: Resolver for structural errors

**Files:**
- Create: `crates/charcoal-semantic/src/resolver.rs`
- Modify: `crates/charcoal-semantic/src/lib.rs`
- Test: `crates/charcoal-semantic/tests/resolver.rs`

**Interfaces:**
- Produces:

```rust
pub fn resolve(program: &charcoal_syntax::Program) -> Vec<charcoal_syntax::Diagnostic>;
```

- [ ] **Step 1: Write failing resolver tests**

```rust
#[test]
fn duplicate_parameters_are_rejected() {
    let out = parse(lex("func f a a:\n  return a\n", 0).tokens, 0);
    let diags = resolve(&out.program);
    assert_eq!(diags[0].code, "CHC201");
}

#[test]
fn break_outside_loop_is_rejected() {
    let out = parse(lex("break\n", 0).tokens, 0);
    assert_eq!(resolve(&out.program)[0].code, "CHC202");
}

#[test]
fn return_outside_function_is_rejected() {
    let out = parse(lex("return 1\n", 0).tokens, 0);
    assert_eq!(resolve(&out.program)[0].code, "CHC203");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-semantic --test resolver`
Expected: FAIL because `resolve` does not exist.

- [ ] **Step 3: Implement the resolver**

Walk statements with a loop-depth counter and a function-depth counter. Duplicate function names and duplicate parameters emit `CHC201`; `break`/`continue` outside a loop emit `CHC202`; `return` outside a function emits `CHC203`; duplicate `elif`/`else` structure is a parser concern and is not repeated here. The resolver does not reject unknown identifiers; that is a runtime concern in M1a.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-semantic --test resolver`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-semantic
git commit -m "feat(semantic): reject structural program errors"
```

---

### Task 8: Bytecode model and verifier

**Files:**
- Create: `crates/charcoal-bytecode/src/op.rs`
- Create: `crates/charcoal-bytecode/src/module.rs`
- Create: `crates/charcoal-bytecode/src/verifier.rs`
- Modify: `crates/charcoal-bytecode/src/lib.rs`
- Test: `crates/charcoal-bytecode/tests/verifier.rs`

**Interfaces:**
- Produces:

```rust
pub enum Constant { Int(i64), Float(f64), Str(String), Bool(bool), Null }
pub enum Op {
    Const(u32), Null, True, False,
    GetLocal(u16), SetLocal(u16), GetGlobal(u32), SetGlobal(u32),
    Pop, Dup,
    Add, Sub, Mul, Div, FloorDiv, Mod, Pow, Neg, Not,
    Eq, Ne, Lt, Le, Gt, Ge,
    Jump(u32), JumpIfFalse(u32), JumpIfTrue(u32),
    MakeFunction(u32), Call(u8), Return,
    MakeList(u16), MakeDict(u16),
    Index, SetIndex, GetProp(u32), SetProp(u32),
    Show, Input,
}
pub struct FunctionProto {
    pub name: String, pub arity: u8, pub locals: u16,
    pub constants: Vec<Constant>, pub code: Vec<Op>, pub lines: Vec<u32>,
}
pub struct Module {
    pub name: String, pub globals: Vec<String>,
    pub functions: Vec<FunctionProto>, pub main: usize,
}
pub fn verify(module: &Module) -> Result<(), Vec<charcoal_syntax::Diagnostic>>;
pub fn serialize(module: &Module) -> Vec<u8>;
pub fn deserialize(bytes: &[u8]) -> Result<Module, Vec<charcoal_syntax::Diagnostic>>;
```

- [ ] **Step 1: Write failing verifier tests**

```rust
#[test]
fn rejects_stack_underflow() {
    let module = Module { name: "t".into(), globals: vec![], main: 0,
        functions: vec![FunctionProto { name: "main".into(), arity: 0, locals: 0,
            constants: vec![], code: vec![Op::Add, Op::Return], lines: vec![1, 1] }] };
    let errs = verify(&module).unwrap_err();
    assert_eq!(errs[0].code, "CHC204");
}

#[test]
fn rejects_bad_jump_target() {
    let module = Module { name: "t".into(), globals: vec![], main: 0,
        functions: vec![FunctionProto { name: "main".into(), arity: 0, locals: 0,
            constants: vec![], code: vec![Op::Jump(99), Op::Return], lines: vec![1, 1] }] };
    assert_eq!(verify(&module).unwrap_err()[0].code, "CHC204");
}

#[test]
fn accepts_a_valid_module() {
    let module = Module { name: "t".into(), globals: vec![], main: 0,
        functions: vec![FunctionProto { name: "main".into(), arity: 0, locals: 0,
            constants: vec![Constant::Int(1)], code: vec![Op::Const(0), Op::Return], lines: vec![1, 1] }] };
    assert!(verify(&module).is_ok());
}

#[test]
fn serialization_round_trips() {
    let module = Module { name: "t".into(), globals: vec![], main: 0,
        functions: vec![FunctionProto { name: "main".into(), arity: 0, locals: 0,
            constants: vec![Constant::Str("مرحبا".into())], code: vec![Op::Const(0), Op::Return], lines: vec![1, 1] }] };
    let bytes = serialize(&module);
    let back = deserialize(&bytes).unwrap();
    assert_eq!(back.name, "t");
    assert!(verify(&back).is_ok());
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-bytecode --test verifier`
Expected: FAIL because the bytecode types do not exist.

- [ ] **Step 3: Implement the model and verifier**

The verifier walks each function with a simulated stack. It rejects: stack underflow, leftover stack on `Return` (except the return value), jump targets outside `code`, `GetLocal`/`SetLocal` at or above `locals`, `Const` at or above `constants.len()`, `Call` arity above 255, and `main` index outside `functions`. Every failure is `CHC204` with the function name and instruction index in the hint. `lines` must have the same length as `code` or verification fails.

`serialize` writes a `CHARCOAL` magic, format version `1`, little-endian lengths and integers, UTF-8 strings, and a BLAKE3 checksum. `deserialize` validates the magic, version, bounds, and checksum before returning a `Module`; malformed input is `CHC204`, never a panic. The format is portable across native, WASM, and robotics hosts.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-bytecode --test verifier`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-bytecode
git commit -m "feat(bytecode): add instruction model and verifier"
```

---

### Task 9: Compiler for expressions

**Files:**
- Create: `crates/charcoal-bytecode/src/compiler.rs`
- Modify: `crates/charcoal-bytecode/src/lib.rs`
- Test: `crates/charcoal-bytecode/tests/compiler_expr.rs`

**Interfaces:**
- Produces:

```rust
pub fn compile(program: &charcoal_syntax::Program, name: &str) -> Result<Module, Vec<charcoal_syntax::Diagnostic>>;
```

- [ ] **Step 1: Write failing expression compiler tests**

```rust
#[test]
fn compiles_precedence_to_postfix_order() {
    let out = parse(lex("show 1 + 2 * 3\n", 0).tokens, 0);
    let module = compile(&out.program, "t").unwrap();
    let code = &module.functions[module.main].code;
    assert!(matches!(code[0], Op::Const(_)));
    assert!(matches!(code[1], Op::Const(_)));
    assert!(matches!(code[2], Op::Mul));
    assert!(matches!(code[3], Op::Add));
    assert!(matches!(code[4], Op::Show));
}

#[test]
fn compiles_globals_and_locals() {
    let out = parse(lex("x = 1\nfunc f a:\n  b = a + x\n  return b\n", 0).tokens, 0);
    let module = compile(&out.program, "t").unwrap();
    assert!(module.globals.contains(&"x".to_string()));
    let f = module.functions.iter().find(|p| p.name == "f").unwrap();
    assert_eq!(f.arity, 1);
    assert!(f.locals >= 2);
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-bytecode --test compiler_expr`
Expected: FAIL because `compile` does not exist.

- [ ] **Step 3: Implement expression compilation**

`Compiler` owns a constant pool per function and a scope stack of local names. Top-level assignments target globals; inside a function, params and assigned names are locals. `show` emits the expression then `Op::Show`. Binary ops emit left, right, op. `and`/`or` use short-circuit jumps. Calls emit callee then args then `Op::Call(argc)`. Lists/dicts emit elements then `MakeList`/`MakeDict`. Member/index emit the object then the name/index then `GetProp`/`Index`. Undefined names in expression position compile to `GetGlobal`; the VM reports `CHC003` at runtime.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-bytecode --test compiler_expr`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-bytecode
git commit -m "feat(bytecode): compile expressions"
```

---

### Task 10: Compiler for statements and functions

**Files:**
- Modify: `crates/charcoal-bytecode/src/compiler.rs`
- Test: `crates/charcoal-bytecode/tests/compiler_stmt.rs`

**Interfaces:**
- Consumes: `compile`.
- Produces: `Module` with `main` and one `FunctionProto` per `func` declaration; function bodies end with `Op::Null, Op::Return` when no explicit return.

- [ ] **Step 1: Write failing statement compiler tests**

```rust
#[test]
fn compiles_if_and_loops_with_patches() {
    let src = "if x:\n  show 1\nelse:\n  show 2\nwhile x:\n  break\nfor i in [1,2]:\n  show i\n";
    let out = parse(lex(src, 0).tokens, 0);
    let module = compile(&out.program, "t").unwrap();
    let code = &module.functions[module.main].code;
    assert!(code.iter().any(|op| matches!(op, Op::JumpIfFalse(_))));
    assert!(code.iter().any(|op| matches!(op, Op::Jump(_))));
}

#[test]
fn compiles_function_and_call() {
    let src = "func add a b:\n  return a + b\nshow add 2 3\n";
    let out = parse(lex(src, 0).tokens, 0);
    let module = compile(&out.program, "t").unwrap();
    assert!(module.functions.iter().any(|p| p.name == "add" && p.arity == 2));
    assert!(module.functions[module.main].code.iter().any(|op| matches!(op, Op::Call(2))));
}

#[test]
fn verifier_accepts_compiled_programs() {
    let out = parse(lex("x = 1\nshow x + 2\n", 0).tokens, 0);
    let module = compile(&out.program, "t").unwrap();
    assert!(verify(&module).is_ok());
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-bytecode --test compiler_stmt`
Expected: FAIL because statement compilation is missing.

- [ ] **Step 3: Implement statement compilation**

Use a patch list for forward jumps: emit a placeholder `Jump(0)`, record its index, then patch it after compiling the target. `if` compiles each branch with `JumpIfFalse` to the next branch and `Jump` to the end. `repeat` compiles a hidden counter local. `for` compiles an iterator local and a loop over `Index`/length. `func` compiles a separate `FunctionProto`; top-level `func` declarations also register a global name bound to a function value at startup. `input name` emits `Op::Input` and stores the result in the target local/global. `return` emits the value (or `Null`) then `Op::Return`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-bytecode --test compiler_stmt`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-bytecode
git commit -m "feat(bytecode): compile statements, loops and functions"
```

---

### Task 11: Values, heap, and mark-sweep GC

**Files:**
- Create: `crates/charcoal-vm/src/value.rs`
- Create: `crates/charcoal-vm/src/heap.rs`
- Create: `crates/charcoal-vm/src/gc.rs`
- Modify: `crates/charcoal-vm/src/lib.rs`
- Test: `crates/charcoal-vm/tests/heap.rs`

**Interfaces:**
- Produces:

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value { Null, Bool(bool), Int(i64), Float(f64), Obj(ObjId) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjId(pub u32);

pub enum Object {
    Str(String),
    List(Vec<Value>),
    Dict(Vec<(Value, Value)>),
    Function(FunctionValue),
}

pub struct FunctionValue { pub proto: u32 }

pub struct Heap { /* private */ }
impl Heap {
    pub fn new() -> Self;
    pub fn alloc(&mut self, object: Object) -> ObjId;
    pub fn get(&self, id: ObjId) -> &Object;
    pub fn get_mut(&mut self, id: ObjId) -> &mut Object;
    pub fn is_alive(&self, id: ObjId) -> bool;
    pub fn collect(&mut self, roots: &[Value]) -> usize;
    pub fn live(&self) -> usize;
}
```

- [ ] **Step 1: Write failing heap tests**

```rust
#[test]
fn allocates_and_reads_strings() {
    let mut heap = Heap::new();
    let id = heap.alloc(Object::Str("مرحبا".into()));
    assert_eq!(heap.get(id), &Object::Str("مرحبا".into()));
    assert_eq!(heap.live(), 1);
}

#[test]
fn collects_an_unreachable_cycle() {
    let mut heap = Heap::new();
    let id = heap.alloc(Object::List(vec![]));
    if let Object::List(items) = heap.get_mut(id) { items.push(Value::Obj(id)); }
    assert_eq!(heap.collect(&[]), 1);
    assert!(!heap.is_alive(id));
}

#[test]
fn keeps_reachable_objects() {
    let mut heap = Heap::new();
    let id = heap.alloc(Object::Str("x".into()));
    assert_eq!(heap.collect(&[Value::Obj(id)]), 0);
    assert!(heap.is_alive(id));
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-vm --test heap`
Expected: FAIL because `Heap` does not exist.

- [ ] **Step 3: Implement the heap and collector**

Use `Vec<Option<Object>>` slots with a free list. `collect` marks roots, traces `List`/`Dict` values and function references, then frees unmarked slots and returns the count. `get`/`get_mut` panic on a dead or invalid id; that is an internal invariant, and the verifier plus VM roots must prevent it. Add `#[cfg(debug_assertions)]` generation checks in a side table to catch stale ids in tests.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-vm --test heap`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-vm
git commit -m "feat(vm): add values, heap and mark-sweep collector"
```

---

### Task 12: VM core: arithmetic, control flow, and runtime errors

**Files:**
- Create: `crates/charcoal-vm/src/frame.rs`
- Create: `crates/charcoal-vm/src/error.rs`
- Create: `crates/charcoal-vm/src/vm.rs`
- Create: `crates/charcoal-vm/tests/support/mod.rs`
- Modify: `crates/charcoal-vm/src/lib.rs`
- Test: `crates/charcoal-vm/tests/vm_core.rs`

**Interfaces:**
- Produces:

```rust
pub trait Host {
    fn write(&mut self, text: &str);
    fn read_line(&mut self, prompt: &str) -> Option<String>;
}

pub type NativeFn = fn(&mut Vm, &[Value]) -> Result<Value, RuntimeError>;

pub struct RuntimeError {
    pub code: &'static str,
    pub message_en: String,
    pub message_ar: String,
    pub line: u32,
    pub stack: Vec<String>,
}

pub struct Vm { /* private */ }
impl Vm {
    pub fn new(module: charcoal_bytecode::Module, host: Box<dyn Host>) -> Self;
    pub fn register_native(&mut self, name: &'static str, arity: u8, function: NativeFn);
    pub fn run(&mut self) -> Result<Value, RuntimeError>;
}
```

- [ ] **Step 1: Write failing VM tests**

```rust
mod support;
use support::run;

#[test]
fn runs_arithmetic_and_show() {
    let (out, value) = run("show 1 + 2 * 3\n");
    assert_eq!(out, "7\n");
    assert_eq!(value.unwrap(), Value::Null);
}

#[test]
fn runs_if_while_and_for() {
    let (out, _) = run("x = 0\nwhile x < 3:\n  show x\n  x = x + 1\nfor i in [7,8]:\n  show i\n");
    assert_eq!(out, "0\n1\n2\n7\n8\n");
}

#[test]
fn division_by_zero_is_a_language_error() {
    let (_, err) = run("show 1 / 0\n");
    assert_eq!(err.unwrap_err().code, "CHC301");
}

#[test]
fn integer_overflow_is_a_language_error() {
    let (_, err) = run("show 9223372036854775807 + 1\n");
    assert_eq!(err.unwrap_err().code, "CHC301");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-vm --test vm_core`
Expected: FAIL because `Vm` does not exist.

- [ ] **Step 3: Implement the interpreter loop and shared test support**

Create `tests/support/mod.rs` with `Capture`, `run(src) -> (String, Result<Value, RuntimeError>)`, and `pub use charcoal_vm::Value;`. Each VM integration test starts with `mod support; use support::{run, Value};`.

Fetch/decode `Op` with an instruction pointer. Maintain a value stack and a locals vector per frame. Numeric ops use checked i64 arithmetic and return `CHC301` on overflow or division by zero. `Show` formats the top value (`null`, `true`, `false`, integers, floats without trailing `.0`, strings verbatim, lists/dicts with a stable format) and calls `Host::write` with a trailing newline. `Input` calls `Host::read_line`; `None` becomes `Null`. `JumpIfFalse` uses CharCoal truthiness. Every loop iteration checks a fuel counter (default 10 million) and returns `CHC301` on exhaustion instead of hanging. Call `Heap::collect` at instruction boundaries when the allocation threshold is exceeded, with the value stack, frame locals, and globals as roots.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-vm --test vm_core`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-vm
git commit -m "feat(vm): execute arithmetic and control flow"
```

---

### Task 13: VM functions, calls, recursion, and stack limits

**Files:**
- Modify: `crates/charcoal-vm/src/vm.rs`
- Test: `crates/charcoal-vm/tests/vm_functions.rs`

**Interfaces:**
- Consumes: `Vm`, `Host`.
- Produces: call frames with `proto`, `ip`, `locals`, and `stack_base`; a maximum call depth of 1,000.

- [ ] **Step 1: Write failing function tests**

```rust
mod support;
use support::run;

#[test]
fn runs_recursive_fib() {
    let src = "func fib n:\n  if n < 2:\n    return n\n  return fib(n - 1) + fib(n - 2)\nshow fib 10\n";
    let (out, _) = run(src);
    assert_eq!(out, "55\n");
}

#[test]
fn arity_mismatch_is_a_language_error() {
    let (_, err) = run("func f a:\n  return a\nshow f 1 2\n");
    assert_eq!(err.unwrap_err().code, "CHC302");
}

#[test]
fn deep_recursion_is_bounded() {
    let (_, err) = run("func f n:\n  return f(n + 1)\nshow f 0\n");
    assert_eq!(err.unwrap_err().code, "CHC303");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-vm --test vm_functions`
Expected: FAIL because calls are not implemented.

- [ ] **Step 3: Implement calls and frames**

On `Call(argc)`, pop `argc` args in reverse order, then pop the callee, resolve a `FunctionValue`, check arity (`CHC302`), push a frame with locals sized from the proto, copy args into locals 0..arity, and continue. `Return` restores the caller frame and pushes the return value. At 1,000 frames return `CHC303` with a hint to use iteration. Function declarations at top level are bound before `main` executes so recursion and forward references work.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-vm --test vm_functions`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-vm
git commit -m "feat(vm): add calls, recursion and stack limits"
```

---

### Task 14: VM collections, indexing, and UTF-8 strings

**Files:**
- Modify: `crates/charcoal-vm/src/vm.rs`
- Test: `crates/charcoal-vm/tests/vm_collections.rs`

**Interfaces:**
- Consumes: `Heap`, `Value`.
- Produces: `MakeList`, `MakeDict`, `Index`, `SetIndex`, `GetProp`, `SetProp`, and string indexing by Unicode scalar value.

- [ ] **Step 1: Write failing collection tests**

```rust
mod support;
use support::run;

#[test]
fn builds_and_indexes_lists_and_dicts() {
    let (out, _) = run("xs = [10, 20, 30]\nshow xs[1]\nd = {\"a\": 1}\nshow d[\"a\"]\n");
    assert_eq!(out, "20\n1\n");
}

#[test]
fn index_assignment_mutates_in_place() {
    let (out, _) = run("xs = [1, 2]\nxs[0] = 9\nshow xs\n");
    assert_eq!(out, "[9, 2]\n");
}

#[test]
fn arabic_string_indexing_uses_scalar_values() {
    let (out, _) = run("s = \"مرحبا\"\nshow s[0]\nshow len s\n");
    assert_eq!(out, "م\n5\n");
}

#[test]
fn out_of_range_index_is_a_language_error() {
    let (_, err) = run("show [1][4]\n");
    assert_eq!(err.unwrap_err().code, "CHC304");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-vm --test vm_collections`
Expected: FAIL because collection ops are not implemented.

- [ ] **Step 3: Implement collections and string indexing**

`MakeList(n)` pops `n` values in order; `MakeDict(n)` pops `n` key/value pairs. `Index` supports list (integer, negative from end), dict (any hashable value; linear scan for M1a), and string (Unicode scalar index). `SetIndex` mutates the heap object. `GetProp` supports `len` on strings/lists/dicts and returns a bound native callable only where needed. Out-of-range and missing-key errors are `CHC304`. `len` counts Unicode scalar values for strings.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-vm --test vm_collections`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-vm
git commit -m "feat(vm): add collections and UTF-8 string indexing"
```

---

### Task 15: Core stdlib and host facade

**Files:**
- Create: `crates/charcoal-std/src/lib.rs`
- Create: `crates/charcoal-runtime/src/lib.rs`
- Test: `crates/charcoal-runtime/tests/run_source.rs`

**Interfaces:**
- Produces:

```rust
pub struct Stdlib;
impl Stdlib {
    pub fn install(vm: &mut charcoal_vm::Vm);
}

pub struct RunResult { pub output: String, pub value: charcoal_vm::Value }
pub struct CheckResult { pub diagnostics: Vec<charcoal_syntax::Diagnostic> }
pub fn run_source(source: &str, name: &str) -> Result<RunResult, Vec<charcoal_syntax::Diagnostic>>;
pub fn check_source(source: &str, name: &str) -> CheckResult;
```

- [ ] **Step 1: Write failing stdlib tests**

```rust
use charcoal_runtime::run_source;

#[test]
fn len_str_abs_and_type_work() {
    let result = run_source("show len [1,2,3]\nshow str 12\nshow abs -4\nshow type 1.5\n", "t").unwrap();
    assert_eq!(result.output, "3\n12\n4\nfloat\n");
}

#[test]
fn input_without_host_input_is_null() {
    let result = run_source("input name\nshow name\n", "t").unwrap();
    assert_eq!(result.output, "null\n");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-runtime --test run_source`
Expected: FAIL because `Stdlib` and `run_source` do not exist.

- [ ] **Step 3: Implement the core natives and runtime facade**

Register `len`, `str`, `int`, `float`, `bool`, `type`, `abs`, `min`, `max`, `range`, and `print` as native functions in the VM's global table. `run_source` lexes, parses, resolves, compiles, verifies, then runs with a capture host; lexer/parser/resolver/compiler diagnostics are returned as `Err`. `check_source` stops after resolution and returns all diagnostics. Host input defaults to `None` when no input is supplied.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-runtime --test run_source`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-std crates/charcoal-runtime
git commit -m "feat(std): add core natives and runtime facade"
```

---

### Task 16: CLI `charcoal run`, `charcoal check`, and `charcoal repl`

**Files:**
- Create: `crates/charcoal-cli/src/lib.rs`
- Create: `crates/charcoal-cli/src/bin/charcoal.rs`
- Create: `crates/charcoal-cli/src/repl.rs`
- Create: `examples/hello.coal`
- Test: `crates/charcoal-cli/tests/cli.rs`

**Interfaces:**
- Produces: `charcoal run <file>`, `charcoal check <file> [--json]`, `charcoal repl`; exit `0` on success, `1` on diagnostics, `2` on usage errors.

- [ ] **Step 1: Write failing CLI tests**

```rust
#[test]
fn run_hello_prints_and_exits_zero() {
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.args(["run", "examples/hello.coal"]);
    cmd.assert().success().stdout("Hello, CharCoal!\n");
}

#[test]
fn check_reports_json_diagnostic_and_exit_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.coal");
    std::fs::write(&file, "show )\n").unwrap();
    let mut cmd = Command::cargo_bin("charcoal").unwrap();
    cmd.args(["check", "--json", file.to_str().unwrap()]);
    cmd.assert().code(1).stdout(predicate::str::contains("\"CHC002\""));
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-cli --test cli`
Expected: FAIL because the binary does not exist.

- [ ] **Step 3: Implement the CLI**

Use `clap` with subcommands. `run` reads the file, calls `run_source`, writes output to stdout, and prints bilingual diagnostics to stderr with `line:col`. `check` prints human diagnostics or a JSON array with `--json`. `repl` reads lines until `exit`, buffers blocks ending in `:`, and reports errors without exiting. `examples/hello.coal` is `show "Hello, CharCoal!"`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-cli --test cli`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-cli examples
git commit -m "feat(cli): add run, check and repl commands"
```

---

### Task 17: `charcoalc build --bytecode` standalone bundle

**Files:**
- Create: `crates/charcoal-cli/src/bundle.rs`
- Create: `crates/charcoal-cli/src/bin/charcoalc.rs`
- Modify: `crates/charcoal-cli/src/bin/charcoal.rs`
- Test: `crates/charcoal-cli/tests/bundle.rs`

**Interfaces:**
- Produces:

```rust
pub const BUNDLE_MAGIC: &[u8; 16] = b"CHARCOALBUNDLE\0\0";
pub fn append_bundle(launcher: &Path, bytecode: &[u8], output: &Path) -> std::io::Result<()>;
pub fn read_bundle(executable: &Path) -> std::io::Result<Option<Vec<u8>>>;
```

- [ ] **Step 1: Write failing bundle tests**

```rust
#[test]
fn builds_and_runs_a_standalone_bundle() {
    let _ = Command::cargo_bin("charcoal").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("hello.coal");
    std::fs::write(&src, "show \"bundled\"\n").unwrap();
    let app = dir.path().join("app");
    let mut build = Command::cargo_bin("charcoalc").unwrap();
    build.args(["build", "--bytecode", src.to_str().unwrap(), "-o", app.to_str().unwrap()]);
    build.assert().success();
    let mut run = Command::new(&app);
    run.assert().success().stdout("bundled\n");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-cli --test bundle`
Expected: FAIL because `charcoalc` and the bundle code do not exist.

- [ ] **Step 3: Implement the bundle**

`charcoalc build --bytecode` compiles source to a serialized `.coalc` byte array, copies the current `charcoal` executable to the output path, and appends `[bytecode][u64 little-endian length][BUNDLE_MAGIC]`. `charcoalc` locates `charcoal` as a sibling of its own executable (`charcoal.exe` on Windows) and returns a usage error if it is missing. `charcoal` checks its own executable at startup: if the last 16 bytes match the magic, it reads the length, rejects a length larger than the remaining file, extracts the bytecode, and runs it; otherwise it runs the CLI. On Unix, set mode `0o755` on the output. On Windows, preserve the `.exe` suffix. The test builds both binaries and is Unix-only for M1a; add a Windows-specific test behind `cfg(windows)`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-cli --test bundle`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-cli
git commit -m "feat(cli): add standalone bytecode bundle"
```

---

### Task 18: Conformance harness and first 20 cases

**Files:**
- Create: `crates/charcoal-conformance/src/runner.rs`
- Modify: `crates/charcoal-conformance/src/lib.rs`
- Create: `tests/conformance/cases/hello/{main.coal,stdout.txt,stderr.txt,exit.txt}`
- Create: 19 more case directories under `tests/conformance/cases/`
- Test: `crates/charcoal-conformance/tests/runner.rs`

**Interfaces:**
- Produces:

```rust
pub struct CaseResult { pub name: String, pub passed: bool, pub detail: String }
pub fn run_cases(root: &std::path::Path) -> Vec<CaseResult>;
```

- [ ] **Step 1: Write the failing runner test**

```rust
#[test]
fn runs_the_seed_cases() {
    let results = run_cases(std::path::Path::new("../../tests/conformance/cases"));
    assert!(!results.is_empty());
    assert!(results.iter().all(|r| r.passed), "{results:#?}");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-conformance --test runner`
Expected: FAIL because `run_cases` does not exist.

- [ ] **Step 3: Implement the runner and seed cases**

The runner executes each case through `charcoal-runtime::run_source`, captures output and diagnostics, and compares stdout/stderr/exit. Seed cases cover: hello, arithmetic precedence, string concat, Arabic string, if/elif/else, while, for, repeat, function call, recursion, list, dict, indexing, index assignment, break, continue, divide-by-zero (`CHC301`), unknown name (`CHC003`), arity error (`CHC302`), out-of-range (`CHC304`). Negative cases put the code in `stderr.txt` and set `exit.txt` to `1`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p charcoal-conformance --test runner`
Expected: PASS with 20 cases.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-conformance tests/conformance
git commit -m "test: add conformance harness and 20 seed cases"
```

---

### Task 19: End-to-end diagnostics, fuzz targets, and M1a acceptance

**Files:**
- Create: `crates/charcoal-runtime/tests/diagnostics.rs`
- Create: `fuzz/Cargo.toml`
- Create: `fuzz/fuzz_targets/lexer.rs`
- Create: `fuzz/fuzz_targets/parser.rs`
- Create: `fuzz/fuzz_targets/compiler.rs`
- Create: `scripts/m1a-acceptance.sh`
- Modify: `.github/workflows/ci.yml`
- Test: `crates/charcoal-runtime/tests/diagnostics.rs`

**Interfaces:**
- Consumes: all prior crates.
- Produces: stable end-to-end diagnostic codes and a repeatable acceptance command.

- [ ] **Step 1: Write failing diagnostic tests**

```rust
use charcoal_runtime::run_source;

#[test]
fn unknown_name_is_charcoal003() {
    let err = run_source("show missing\n", "t").unwrap_err();
    assert_eq!(err[0].code, "CHC003");
}

#[test]
fn type_mismatch_is_charcoal302() {
    let err = run_source("show 1 + \"x\"\n", "t").unwrap_err();
    assert_eq!(err[0].code, "CHC302");
}

#[test]
fn diagnostic_has_both_languages() {
    let err = run_source("show missing\n", "t").unwrap_err();
    assert!(!err[0].message_en.is_empty());
    assert!(!err[0].message_ar.is_empty());
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p charcoal-runtime --test diagnostics`
Expected: FAIL until the VM maps unknown names and type errors to the stable codes.

- [ ] **Step 3: Implement the diagnostic mapping and fuzz targets**

Map unknown globals to `CHC003`, type mismatches/arity to `CHC302`, overflow/divide-by-zero/fuel exhaustion to `CHC301`, call-depth to `CHC303`, and index/key errors to `CHC304`. Every runtime error includes English and Arabic text. Add fuzz targets that feed arbitrary bytes to `lex`, to `lex` + `parse`, and to `lex` + `parse` + `compile` + `verify`; each asserts no panic. `scripts/m1a-acceptance.sh` runs `cargo fmt --all --check`, clippy, the workspace tests, the 20 conformance cases, and `charcoal run examples/hello.coal`.

- [ ] **Step 4: Run the acceptance command**

Run: `bash scripts/m1a-acceptance.sh`
Expected: all checks pass; 20 conformance cases pass; hello prints `Hello, CharCoal!`.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-runtime fuzz scripts .github
git commit -m "test: add end-to-end diagnostics, fuzzing and M1a acceptance"
```

---

## M1a exit criteria

- `cargo test --workspace` passes.
- `cargo fmt --all --check` and clippy with `-D warnings` pass.
- `bash scripts/m1a-acceptance.sh` passes.
- `charcoal run examples/hello.coal` prints `Hello, CharCoal!`.
- `charcoalc build --bytecode` produces a standalone executable that runs without the CharCoal install.
- 20 conformance cases pass, including Arabic text and malformed-input diagnostics.
- No `unsafe` code in M1a crates.

## Next plan

M1b adds classes, `use` modules, async/await, fuzzy keyword repair, the full 2.0 example suite, and the 300+ conformance gate. M2 adds packages and the engine. M3–M5 follow the design doc.
