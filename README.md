# CharCoal

**CharCoal** is a beginner-friendly programming language with a native Rust core, a portable stack-based bytecode VM, and bilingual (English + Arabic) diagnostics.

> لغة برمجة عربية/إنجليزية للمبتدئين، مكتوبة بلغة Rust، بمفسّر أصلي ورسائل أخطاء ثنائية اللغة.

## Status

The **M1a native core** and **M1b classes** are complete:

- UTF-8 lexer, parser, resolver, bytecode compiler and verifier
- GC-backed stack VM with arithmetic, control flow, functions, recursion, lists, dictionaries and Unicode strings
- Classes, instances, `me`, `init` and single inheritance
- Core standard library: `len`, `str`, `int`, `float`, `bool`, `type`, `abs`, `min`, `max`, `range`, `print`
- `charcoal run`, `charcoal check` and `charcoal repl`
- `charcoalc build --bytecode` standalone bundles
- 24 conformance cases, bilingual diagnostics and fuzz targets

## Quick start

```bash
cargo build -p charcoal-cli --bins

./target/debug/charcoal run examples/hello.coal
./target/debug/charcoal check examples/hello.coal
./target/debug/charcoal repl
```

Build a standalone executable:

```bash
./target/debug/charcoalc build --bytecode examples/hello.coal -o /tmp/hello
/tmp/hello
```

## Example

```text
show "Hello, CharCoal!"

func add a b:
  return a + b

show add 2 3
```

Classes and methods use `me` for the current instance:

```text
class Person:
  func init name:
    me.name = name

  func greet:
    show "Hi " + me.name

p = Person("Ali")
p.greet()
```

Classes support single inheritance with `inherit`; a subclass method overrides the
base method of the same name.

Blocks can use indentation or braces, and the two styles can be mixed:

```text
func greet name {
  أظهر "أهلاً " + name
}

if true {
  greet("علي")
} else {
  أظهر "مش تمام"
}
```

Arabic keyword aliases are accepted, so the same class can be written as:

```text
فئة شخص:
  دالة أنشئ اسم:
    أنا.اسم = اسم

  دالة رحب:
    أظهر "أهلاً " + أنا.اسم

ش = شخص("علي")
ش.رحب()
```

`أنا` is an alias for `me`, and `أنشئ` is an alias for `init`. English and Arabic
keywords can be mixed in the same file.

Source files use the `.coal` extension.

## Diagnostics

| Code | Meaning |
| --- | --- |
| `CHC001` | Lexer error: invalid token, indentation, or unterminated string |
| `CHC002` | Parser error: expected token or malformed statement |
| `CHC003` | Unknown name |
| `CHC201`–`CHC204` | Resolver / compiler errors |
| `CHC301` | Arithmetic error, overflow, division by zero, or fuel exhaustion |
| `CHC302` | Type mismatch or wrong arity |
| `CHC303` | Call-depth limit |
| `CHC304` | Index or key out of range |

Every runtime diagnostic includes both English and Arabic text.

## Workspace

| Crate | Role |
| --- | --- |
| `charcoal-syntax` | Source maps, tokens, lexer, AST, parser, diagnostics |
| `charcoal-semantic` | Name resolution |
| `charcoal-bytecode` | Bytecode model, compiler, verifier and serialization |
| `charcoal-vm` | Heap, GC, call frames and bytecode execution |
| `charcoal-std` | Native standard-library functions |
| `charcoal-runtime` | Host facade (`compile_source`, `run_source`, `run_module`) |
| `charcoal-cli` | `charcoal` and `charcoalc` binaries |
| `charcoal-conformance` | Conformance-case loader and runner |

## Verification

```bash
bash scripts/m1a-acceptance.sh
```

This runs formatting checks, clippy, all workspace tests, the conformance suite and the hello-world example.

## License

MIT OR Apache-2.0.
