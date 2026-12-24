# Cortex Language Specification

Status: working specification for the M1b implementation, including the async
basics added in this audit. It describes the behavior that the current source
and tests implement. Where the implementation is known to be incomplete, the
gap is marked **LIMITATION** rather than presented as a stable guarantee.

Normative keywords are **MUST**, **MUST NOT**, **SHOULD** and **MAY**.

## 1. Source text

- Source is UTF-8.
- Keywords are English and case-sensitive.
- Identifiers and string contents may contain Arabic and any other Unicode
  scalar value. Arabic is data, not syntax.
- `#` starts a comment that runs to the end of the line.
- Lines end with `\n` or `\r\n`. A lone `\r` is not a line terminator.
- Indentation uses spaces or tabs. Mixing tabs and spaces in one indentation
  prefix is `CTX001`.
- A file may use indentation blocks, brace blocks, or both, and the two forms
  may nest in either direction.

## 2. Lexical grammar

```ebnf
program     := (statement | ";")*
block       := [":"] NEWLINE INDENT statement+ DEDENT
             | [":"] statement
             | "{" statement* "}"
statement   := use_stmt | assignment | show_stmt | input_stmt
             | if_stmt | repeat_stmt | while_stmt | for_stmt
             | func_decl | class_decl | return_stmt | break_stmt
             | continue_stmt | try_stmt | throw_stmt | match_stmt | expr_stmt
```

`use NAME` is handled by the project loader before the parser sees the file. It
is a textual module expansion, not an AST import. `use` MUST appear at the start
of a line and is resolved by `cortex-engine`.

## 3. Values and types

The runtime value kinds are:

| Kind | Representation |
|---|---|
| null | absence of a value |
| boolean | `true`, `false` |
| integer | signed 64-bit |
| float | IEEE-754 binary64 |
| string | UTF-8 text |
| list | ordered, mutable |
| dictionary | insertion-ordered, mutable |
| function | first-class callable |
| class | first-class class object |
| instance | object with fields and a class |
| bound method | method plus receiver |
| future | scheduled async task result |

Functions, classes, instances, bound methods and futures are not printed as
source data. `show` prints `<function>`, `<class>`, `<X instance>`,
`<bound method>` and `<future>` respectively.

### 3.1 Integers

- Integers are checked signed 64-bit values. Overflow is `CTX301`.
- `+`, `-`, `*`, `//` and `%` preserve integers when both operands are integers.
- `*` also repeats text: `"ab" * 3` is `"ababab"`. The count is capped at
  1,000,000 and the result at 64 MiB (`CTX314`).
- `/` always produces a float. `4 / 2` prints `2` but `type 4 / 2` is `float`.
- `//` is floor division: `-5 // 2` is `-3`.
- `%` uses the same sign convention as floor division: `-5 % 2` is `1`.
- Division or modulo by zero is `CTX301`.
- An integer literal outside the `i64` range is `CTX002`; the lexer currently
  stores `0` as a recovery value and reports the diagnostic.

### 3.2 Floats

- Floats are binary64.
- Float overflow follows IEEE-754; it is not a language error.
- `0.0 / 0.0` is `CTX301` because division by zero is checked before IEEE
  propagation.
- Float formatting uses the shortest round-tripping representation.
- Decimal exponent literals (`1e3`, `1.5e-2`) and `_` digit separators are supported.

### 3.3 Strings

- Strings are UTF-8.
- `len(s)` and indexing count Unicode scalar values, not bytes.
- `s[i]` returns a one-scalar string. Negative indexes count from the end.
- An out-of-range index is `CTX304`.
- `+` concatenates two strings. `"a" + 1` is `CTX302`.
- `==` and `!=` compare string contents.
- `<`, `<=`, `>`, `>=` compare strings lexicographically.
- Strings are immutable.
- `len`, indexing and `reverse_text` count Unicode scalar values.
  `display_width(s)` counts terminal columns (wide/emoji 2, combining 0,
  ZWJ/VS16 clusters 2); `grapheme_count(s)` counts user-perceived characters.
- Source and text input strip a leading UTF-8 BOM; U+2028 and U+2029 are
  treated as line breaks by the lexer, `lines`, `read_file` and `read_line`.
- `display_width` follows Unicode terminal width; legacy cowsay's
  `string-width` may count some emoji as 1, so mixed emoji/CJK balloons can
  wrap one line differently. Cortex keeps the Unicode-correct width.
- `"""..."""` is a raw multiline string; newlines are preserved and no escape
  processing is applied. `"""` inside the body must be escaped by ending the
  literal and concatenating.
- `f"..."` and `f"""..."""` interpolate `{expression}` by converting each value
  with `str`; `{{` and `}}` produce literal braces.
- A line ending in a binary operator, `and`/`or`/`not`, `to`, `in`, `is`, a
  comparison word, a comma or a dot continues on the next line; the
  continuation line's indentation is ignored.

### 3.4 Lists and dictionaries

- Lists are ordered and mutable; dictionaries preserve insertion order and are
  mutable.
- `xs[i] = value` mutates the list. `d[key] = value` mutates the dictionary.
- Negative list indexes count from the end.
- Missing list indexes, missing dictionary keys and missing instance fields are
  `CTX304`.
- Lists and dictionaries compare structurally. `[1] == [1]` is `true`, and two
  dictionaries are equal when they have the same keys and equal values. A
  duplicate key in a dictionary literal keeps its first position and its last
  value.
  Structural equality is cycle-safe: recursive containers compare
  coinductively instead of looping forever.
- Classes, instances, functions and bound methods compare by identity.

### 3.4.1 Names and statements

- `func add(a, b) { ... }`, `func add a b { ... }`, `add(1, 2)` and
  `add 1 2` are equivalent; empty parentheses are optional.
- Reserved words such as `set`, `show`, `if`, `func`, `lambda`, `return`, `and` and `or`
  cannot be used as function names, parameters or assignment targets. The
  parser reports `CTX002` and names the reserved word.
- Assigning an existing module-level name inside a function updates that
  binding. A parameter with the same name shadows the global, and a name that
  is not already global stays local.
- `set x to value`, `set x = value`, `let x to value` and compound forms such
  as `set x += 1` are supported.

### 3.5 Equality and comparison

- `null` equals only `null`.
- Booleans compare by value; `true == 1` is `false`.
- Integers and floats compare numerically; `1 == 1.0` is `true`.
- Strings compare by contents.
- Lists and dictionaries compare structurally and recursively.
- Classes, instances, functions and bound methods compare by identity.
- Ordering (`<`, `<=`, `>`, `>=`) is defined for two numbers or two strings.
  Cross-type ordering and ordering of lists/objects are `CTX302`.
- `x in y` tests list membership, substring presence for two strings, and key
  presence for dictionaries; `x not in y` negates it. Any other right operand
  is `CTX302`.
- `xs[a:b]` slices lists and strings; either bound may be omitted, and
  negative bounds count from the end.
- Comparison chains are supported: `1 < 2 < 3` means `1 < 2 and 2 < 3`.
  Every operand is evaluated once and later operands are skipped when an
  earlier comparison is false.

## 4. Truthiness

`false`, `null`, `0`, `0.0`, `""`, `[]` and `{}` are false. Everything else is
true, including functions, classes, instances and non-empty collections.
`and`/`or` short-circuit and return one of their operands.

## 5. Expressions and precedence

From lowest to highest binding:

1. `or`, `||`
2. `and`, `&&`
3. `not`, `!`
4. comparisons: `==`, `!=`, `<`, `<=`, `>`, `>=`, `in`, `not in`, natural-language forms
5. `+`, `-`
6. `*`, `/`, `//`, `%`
7. unary `-`
8. power `**` (right-associative)
9. postfix call `f(...)`, index `xs[...]`, slice `xs[a:b]`, member `obj.name`
10. atoms: literals, identifiers, `(...)`, `[...]`, `{...}`

Consequences of the current implementation:

- `-2 ** 2` is `-(2 ** 2) = -4`.
- `2 ** 3 ** 2` is `2 ** (3 ** 2) = 512`.
- `not a == b` parses as `not (a == b)`.
- `not a and b` parses as `(not a) and b`.

### Keyword arguments

Calls accept named arguments after any positional ones:

```text
canvas_text(text="Hello", x=10, y=20, size=14, color="red")
greet("Ali", greeting="salam")
```

- A user function or method binds each name to its parameter, then fills the
  remaining parameters from their defaults. Passing an unknown name, the same
  parameter twice, or omitting a required parameter is `CTX302`.
- A positional argument cannot follow a keyword argument (`CTX204`).
- The variadic parameter (`*rest`) cannot be passed by name.
- Builtins accept keyword arguments only for the parameters they advertise;
  `canvas_*`, `http_*`, `tcp_*`, `serialize`, `round`, `slice`, `join`, `split`,
  `pad_left` and `pad_right` are covered. Other builtins report
  `does not accept keyword arguments`.

## 6. Statements and control flow

- `if COND:` / `elif COND:` / `else:`; `then` and `otherwise` are aliases.
- `while COND:` and `loop:`; `break` and `continue` are legal only inside a
  loop (`CTX202` otherwise).
- `repeat N times:` evaluates `N` once and runs the body `N` times. `N` must be
  a non-negative integer; other values are `CTX302`.
- `for x in iterable:` iterates a list (elements), string (scalars) or
  dictionary (keys). Iteration is snapshot-based for dictionaries; mutating a
  dictionary during its loop does not change the current key list.
- `for i from A to B:` iterates inclusive `A..=B`.
- `match VALUE { PATTERN: BLOCK ... else: BLOCK }` evaluates `VALUE` once,
  compares it with literal patterns using normal equality, and runs the first
  matching block. `else` and `_` are the default arm. Without a match and
  without a default, the statement has no effect. Patterns are scalar, list or
  dictionary literals, compared structurally, and do not bind names.
  Indentation arms (`match VALUE:` + indented arms) are also accepted.

## 7. Variables and scope

- Top-level assignment creates a global.
- Assignment inside a function to an existing global updates that global. A
  parameter with the same name shadows it, and a name that is not already
  global stays local.
- Reads inside a function resolve to a local if one exists, otherwise a global.
- Unknown names are `CTX003`. When compiling through the runtime, the resolver
  reports them before execution; `cortex check` surfaces them statically.
- Functions may be nested inside functions and methods (up to the parser and
  compiler depth limit of 64). A nested function captures the enclosing locals
  it reads or assigns by reference (via shared cells), so rebinding, counters
  and self-recursion work at any depth.
- Top-level functions and classes MUST be declared at the top level. A function
  declaration inside a top-level `if`/loop is rejected with `CTX204`; it is not
  silently dropped.
- Names that are neither defined in the program nor provided by the standard
  library are rejected with `CTX003` during resolution, before execution.

## 8. Functions

```text
func name a b:
  return a + b
```

- `fn`, `function` and `method` are aliases for `func`.
- Parameters are positional. Wrong arity is `CTX302`.
- A function without `return` returns `null`.
- Calls are limited to 1,000 active frames; exceeding it is `CTX312`.
- Functions are first-class values.
- `lambda x, y: expr` is an anonymous function expression. It captures
  enclosing locals the same way a nested `func` does.

### 8.1 Async functions

```text
async func add a b:
  return a + b

f = add(2, 3)
show await f
```

- `async func` returns a future value.
- `async func` creates a cooperative task and returns a `future` immediately.
  The task runs when the scheduler gets control.
- `await` suspends the current task while the future is pending and resumes it
  with the value when the task completes. `await` on a fulfilled future returns
  the value immediately; `await` on a non-future is the identity.
- Errors escaping an async task reject its future. `await` rethrows the payload;
  a rejected future is never thrown at call time. A rejected future that is
  never awaited raises `CTX307` when the program ends.
- `pending()` returns a future that never completes by itself; `cancel(future)`
  marks a pending future as cancelled, stops its task and recursively cancels the
  future that task was waiting on. Awaiting a cancelled future raises `CTX308`.
- If no task can run and pending futures remain, execution fails with `CTX309`.
- Calling an async function without `await` is allowed; queued tasks are
  drained after `main` returns, so their side effects still happen.
- A future and every suspended task frame/stack are GC-traced.
- `await` is validated before execution: an `await` inside a synchronous
  function is `CTX204`.
- **LIMITATION:** tasks are cooperative and run on one thread; there is no
  preemptive scheduling or parallelism.

## 9. Classes and inheritance

```text
class Person:
  func init name:
    me.name = name

  func greet:
    show "Hi " + me.name

p = Person("Ali")
p.greet()
```

- A class body contains only method declarations.
- `me` is the receiver and is local slot 0 in every method.
- `init` runs on construction and always returns the instance.
- A class without `init` takes no constructor arguments.
- Method lookup walks the class and its base chain.
- A subclass overrides a method with the same name.
- Single inheritance: `class Dog inherit Animal:`.
- There is no `super` keyword. Reuse a base method with the class value:
  `Base.method(me, args)` (for example `A.init(me, x)`), which passes the
  current receiver explicitly.
- Classes MUST be declared at the top level.

## 10. Exceptions

```text
try:
  throw "problem"
catch err:
  show err
else:
  show "no error"
finally:
  show "cleanup"
```

- `try` requires a `catch` block, a `finally` block, or both.
- `else` (only with `catch`) runs when the body finished without an error and
  before `finally`; it is skipped when `catch` ran.
- `finally` runs after normal completion, after `catch`, before an error from
  the `catch` body is re-raised, and before a `return`, `break` or `continue`
  leaves the `try` or `catch` body. Nested `finally` blocks run innermost
  first. An error raised inside `finally` propagates to the enclosing handler
  instead of being caught by the same `try`.
- `throw` and `raise` are aliases.
- A caught runtime error is bound as a string such as
  `CTX301: division by zero`.
- `error_kind(err)` returns a stable family such as `ValueError`, `TypeError`,
  `IndexError`, `MemoryError`, `TimeoutError` or `RecursionError`;
  `error_code`/`error_message` return the code and message.
- `throw err` on a caught error keeps its code, and
  `throw {"code": "CTX304", "message": "missing row", "data": row}` raises that
  code with a payload read back through `error_data`.
- `throw "wrapper" from err` attaches the original error as the cause; read it
  with `error_cause(new_err)` (a dict with its own code/message/data).
- A thrown value keeps its original type.
- An uncaught throw of a plain value is `CTX307`.
- Leaving a `try` through `return`, `break` or `continue` removes its handler.
- Stack overflow at 1,000 active frames raises `CTX312`. The heap and string
  limits raise `CTX310`/`CTX313`; these limits are enforced while the handler
  runs, so a handler cannot allocate without bound.

## 11. Modules and packages

- `use mathx` is expanded by the project loader, not parsed as a core statement.
- Resolution order: importing file's directory, `packages/<name>.cortex`,
  `packages/<name>/main.cortex`, `plugins/`, `src/<name>.cortex`, project root.
- A standalone file outside a project resolves imports next to the file with
  the same order, rooted at the file's directory.
- Dotted names map to directories.
- Duplicate imports are skipped; recursion depth is 16.
- Diagnostics from expanded modules map back to the imported file and line.
- **LIMITATION:** this is textual expansion, not a separate compilation unit or
  namespace system.

## 12. Standard library

The core registers 149 native functions, including `len`, `str`, `int`, `float`,
`bool`, `type`, `abs`, `min`, `max`, `range`, `print`, `read_line`, `matches`,
`find`, `replace`, `assert`, `assert_eq`, `pending` and `cancel`. Collections,
math, text and encoding helpers are registered from `cortex-std`.

### Canvas

`canvas_new(width, height)` creates an RGBA framebuffer (1..=4096 per side,
at most 64 MiB). `canvas_width`/`canvas_height` report its size;
`canvas_clear`, `canvas_pixel`, `canvas_get`, `canvas_line`, `canvas_rect`,
`canvas_fill_rect` and `canvas_circle` draw into it. Colors are 0-255
integers. The framebuffer is host-visible; the web build renders it into
`<canvas>`.

### Host I/O

`read_file`/`write_file`/`file_exists`/`env`/`args`/`sleep` call the host. The
native host uses the filesystem, environment, process arguments and thread
sleep; the browser host reports file I/O as unavailable (`CTX311`) and returns
null/empty for the rest.

`input name` reads a line into a variable. `input` is also accepted as a
parameter name and as an identifier in expressions; only a statement that
starts with `input` is the input statement.

On `wasm32` the host queues lines with the `cortex_push_input` export;
`read_line()` and `input` consume them in order.

**LIMITATION:** on `wasm32` there is no system clock; `now_ms()` and `now_s()`
return `0` instead of panicking. Measure elapsed time from the host.

The package catalog contains 100 packages with 1204 exported functions. A
package is a normal `.cortex` module installed into `packages/`.

**LIMITATION:** not every function has a written contract and edge-case test.
`docs/STANDARD_LIBRARY.md` is a 1.0 deliverable.

## 13. Errors and limits

Stable diagnostic families:

- `CTX001` lexer
- `CTX002` parser
- `CTX003` unknown name
- `CTX004` reserved (formerly malformed bytecode container)
- `CTX005` reserved (formerly verifier)
- `CTX201`–`CTX204` resolver/compiler; `CTX204` also reports a malformed
  bytecode container and verifier failures
- `CTX301` arithmetic, overflow, division by zero
- `CTX302` type mismatch or wrong arity
- `CTX303` debugger stop
- `CTX304` index/key/field error
- `CTX305` invalid regular expression
- `CTX306` assertion failure
- `CTX307` uncaught throw
- `CTX308` cancelled future
- `CTX309` async deadlock
- `CTX310` heap byte limit
- `CTX311` host I/O (`read_file`/`write_file`)
- `CTX312` stack overflow (call depth)
- `CTX313` wall-clock timeout
- `CTX314` collection, text or live-object capacity limit
- `CTX399` internal native error (a builtin panicked; catchable like any runtime error)

Runtime limits:

- execution: unlimited instructions; use `--timeout` for a wall-clock cap
- call depth: 1,000 frames; exceeding it is `CTX312`
- heap: 64 MiB bytes (`CTX310`) and 1,000,000 live objects (`CTX314`)
- one string: 64 MiB
- range and collection helpers: 1,000,000 elements (`CTX314`)
- text helpers that build strings: 64 MiB
- `read_dir`: 1,000,000 entries
- `read_file`: 64 MiB of UTF-8 text
- heap bytes: 64 MiB by default; exceeding it is `CTX310`
- **LIMITATION:** there is no wall-clock cap for native regex matching.

## 14. Determinism and compatibility

- Same source and host input SHOULD produce the same output on every host.
- Dictionary iteration is insertion order.
- Float formatting is shortest round-trip.
- Bytecode has a magic string, version `1`, a BLAKE3 checksum, and a verifier.
  **LIMITATION:** the format has no published compatibility policy yet; that is
  a 1.0 deliverable.

## 15. Known gaps that MUST be closed before 1.0

See `docs/CORTEX_1_0_AUDIT.md` and `docs/CORTEX_1_0_ROADMAP.md`. The largest
remaining language-level gaps are async scheduling/rejection and
classes/instances as ordered values. Control-flow
verification, structural collection equality, dictionary `for` iteration,
multi-line collection/call/parenthesized expressions, and stdin-backed `input`
and `read_line()` are implemented.
