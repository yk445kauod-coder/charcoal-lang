# CharCoal M1b-1: Classes and Methods Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add class declarations, methods, `me`, construction, and single inheritance to the CharCoal native core.

**Architecture:** Classes are ordinary heap objects. The compiler emits a base value, method-name/function pairs, then `MakeClass`; the VM allocates a class object and binds methods. Instances hold fields plus a class reference; property access resolves fields first and then walks the class chain for a bound method. Method frames reserve local slot 0 for `me`.

**Tech Stack:** Rust workspace, existing parser/compiler/VM, stack-based bytecode, mark-sweep GC.

**Spec:** `docs/superpowers/specs/2026-12-11-charcoal-v3-design.md`, `spec/grammar.ebnf`

## Global Constraints

- `#![forbid(unsafe_code)]` in all core crates except `charcoal-ffi`.
- Every diagnostic has English and Arabic text.
- Bytecode stays deterministic, portable, verified before execution.
- No new external dependencies.
- Existing M1a behavior and tests must keep passing.

## Review Focus

- A class with no `init` and no arguments must construct successfully.
- A class with an `init` must run it and return the instance, ignoring any explicit `return` value.
- An inherited method must resolve through the base chain, while a subclass override wins.
- Missing properties/methods must be `CHC304`, not a panic.
- A method using `me` must not accidentally read a global or another local.

---

### Task 1: Parse and resolve class declarations

**Files:**
- Modify: `crates/charcoal-syntax/src/ast.rs`
- Modify: `crates/charcoal-syntax/src/parser.rs`
- Modify: `crates/charcoal-semantic/src/resolve.rs`
- Test: `crates/charcoal-syntax/tests/parser_stmt.rs`
- Test: `crates/charcoal-semantic/tests/resolve.rs`

**Interfaces:**
- Produces: `Stmt::Class { name: String, base: Option<String>, body: Block, span: Span }`.
- Produces: parser support for `class Name:` and `class Name inherit Base:`.
- Produces: resolver validation of class names, duplicate methods, duplicate parameters, and non-function class-body statements.

- [ ] **Step 1: Write failing parser and resolver tests**

```rust
#[test]
fn parses_class_with_inheritance_and_methods() {
    let parsed = parse_source("class Dog inherit Animal:\n  func speak:\n    show \"woof\"\n");
    assert!(parsed.diagnostics.is_empty());
    assert!(matches!(&parsed.program.statements[0], Stmt::Class { name, base: Some(base), .. } if name == "Dog" && base == "Animal"));
}

#[test]
fn rejects_duplicate_method_names() {
    let out = resolve_source("class A:\n  func f:\n    return 1\n  func f:\n    return 2\n");
    assert!(out.diagnostics.iter().any(|d| d.code == "CHC201"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p charcoal-syntax --test parser_stmt && cargo test -p charcoal-semantic --test resolve`
Expected: FAIL because `Stmt::Class` and class parsing do not exist.

- [ ] **Step 3: Implement AST, parser, and resolver support**

Add `Stmt::Class` to the AST. In `parse_statement`, consume `Keyword::Class`, parse the name, optional `Keyword::Inherit` base, `:`, and a block. In the resolver, add a class-name set, validate methods, and resolve each method body with `function_depth` incremented.

- [ ] **Step 4: Run tests**

Run: `cargo test -p charcoal-syntax --test parser_stmt && cargo test -p charcoal-semantic --test resolve`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-syntax crates/charcoal-semantic
git commit -m "feat(syntax): parse and resolve class declarations"
```

---

### Task 2: Add `MakeClass` bytecode and verification

**Files:**
- Modify: `crates/charcoal-bytecode/src/op.rs`
- Modify: `crates/charcoal-bytecode/src/module.rs`
- Modify: `crates/charcoal-bytecode/src/verifier.rs`
- Test: `crates/charcoal-bytecode/tests/verifier.rs`

**Interfaces:**
- Produces: `Op::MakeClass(u32, u16)` where the first operand is the class-name constant index and the second is the method count.
- Stack effect: consumes one base value plus `method_count * 2` method-name/function values, produces one class value.

- [ ] **Step 1: Write failing verifier tests**

```rust
#[test]
fn make_class_stack_effect_is_valid() {
    let module = module_with(vec![
        Op::Null,
        Op::Const(0),
        Op::MakeFunction(0),
        Op::MakeClass(1, 1),
        Op::Return,
    ]);
    assert!(verify(&module).is_ok());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p charcoal-bytecode --test verifier`
Expected: FAIL because `Op::MakeClass` does not exist.

- [ ] **Step 3: Implement opcode, serialization, and verification**

Add `MakeClass` as opcode `39`. Serialize/deserialize it as `u32` name index + `u16` method count. Verify the name constant exists and is a string, and apply the stack effect above.

- [ ] **Step 4: Run tests**

Run: `cargo test -p charcoal-bytecode`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-bytecode
git commit -m "feat(bytecode): add MakeClass opcode"
```

---

### Task 3: Compile classes, methods, and `me`

**Files:**
- Modify: `crates/charcoal-bytecode/src/compiler.rs`
- Test: `crates/charcoal-bytecode/tests/compiler_stmt.rs`

**Interfaces:**
- Consumes: `Stmt::Class` and `Op::MakeClass`.
- Produces: class globals bound before `main` runs; method protos with `me` at local slot 0 and parameters from slot 1.

- [ ] **Step 1: Write a failing compiler test**

```rust
#[test]
fn compiles_class_and_methods() {
    let module = compile_source("class A:\n  func f:\n    return me\nshow A()\n");
    assert!(module.functions.iter().any(|f| f.name == "f"));
    assert!(module.functions.iter().any(|f| f.code.contains(&Op::MakeClass(0, 1))));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p charcoal-bytecode --test compiler_stmt`
Expected: FAIL because class compilation is missing.

- [ ] **Step 3: Implement class compilation**

Preassign method proto indices in `Compiler::new`. In `compile_main`, emit the base value, each method name plus `MakeFunction`, then `MakeClass(name_constant, method_count)` and bind the class global. Compile methods with `me` declared first.

- [ ] **Step 4: Run tests**

Run: `cargo test -p charcoal-bytecode`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-bytecode
git commit -m "feat(bytecode): compile classes and methods"
```

---

### Task 4: Execute classes and instances in the VM

**Files:**
- Modify: `crates/charcoal-vm/src/value.rs`
- Modify: `crates/charcoal-vm/src/frame.rs`
- Modify: `crates/charcoal-vm/src/gc.rs`
- Modify: `crates/charcoal-vm/src/vm.rs`
- Test: `crates/charcoal-vm/tests/vm_classes.rs`

**Interfaces:**
- Produces: `Object::Class`, `Object::Instance`, `Object::BoundMethod`.
- Produces: class calls create instances, run `init` when present, and return the instance.
- Produces: instance property reads check fields, then walk the class chain for methods.

- [ ] **Step 1: Write failing VM tests**

```rust
#[test]
fn constructs_instances_and_calls_methods() {
    let (out, value) = run("class Person:\n  func init name:\n    me.name = name\n  func greet:\n    show \"Hi \" + me.name\np = Person(\"Ali\")\np.greet()\n");
    assert_eq!(out, "Hi Ali\n");
    assert!(value.is_ok());
}

#[test]
fn inherited_methods_and_overrides_work() {
    let (out, _) = run("class A:\n  func speak:\n    show \"a\"\nclass B inherit A:\n  func speak:\n    show \"b\"\nb = B()\nb.speak()\n");
    assert_eq!(out, "b\n");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p charcoal-vm --test vm_classes`
Expected: FAIL because class objects and `MakeClass` are missing.

- [ ] **Step 3: Implement VM class execution**

Add class/instance/bound-method heap objects and GC tracing. Implement `MakeClass`, instance construction, method lookup through the base chain, bound-method calls, and `me` in local slot 0. Use `CHC304` for missing properties/methods and `CHC302` for bad arity.

- [ ] **Step 4: Run tests**

Run: `cargo test -p charcoal-vm`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/charcoal-vm
git commit -m "feat(vm): execute classes, instances and inheritance"
```

---

### Task 5: End-to-end class conformance and docs

**Files:**
- Create: `tests/conformance/cases/class_basic/main.coal`, `stdout.txt`, `stderr.txt`, `exit.txt`
- Create: `tests/conformance/cases/class_inheritance/main.coal`, `stdout.txt`, `stderr.txt`, `exit.txt`
- Modify: `README.md`
- Modify: `spec/grammar.ebnf`
- Modify: `spec/semantics.md`

- [ ] **Step 1: Add two conformance cases**

Add one basic class/`init`/method case and one inheritance/override case, each with the expected stdout and exit `0`.

- [ ] **Step 2: Run the conformance suite**

Run: `cargo test -p charcoal-conformance --test runner`
Expected: PASS with 22 cases.

- [ ] **Step 3: Update docs**

Document class syntax, `me`, construction, single inheritance, and method lookup in the grammar and semantics files. Add a class example to the README.

- [ ] **Step 4: Run acceptance**

Run: `bash scripts/m1a-acceptance.sh`
Expected: PASS and `Hello, CharCoal!`.

- [ ] **Step 5: Commit and push**

```bash
git add tests/conformance README.md spec
git commit -m "test: add class conformance cases and docs"
git push origin main
```
