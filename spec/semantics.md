# Cortex Semantics (M1b)

This document is normative for M1b. The design document is the authority for
anything not fixed here; `spec/decisions.md` records resolved choices.

Keywords are English. Identifiers and string literals are UTF-8, so Arabic names
and text are supported as data.

Blocks may use indentation with an optional `:` or braces (`{ ... }`). Braces are
layout independent; indentation inside them is ignored. A semicolon separates
statements on one line.

Natural-language spellings are aliases, not new semantics:

- `fn` is `func`; `ret` is `return`.
- `set x to v`, `let x be v`, and `set x v` assign like `x = v`.
- `repeat n times` is `repeat n`; `for each x in xs` is `for x in xs`.
- `for i from a to b` iterates `a` through `b` inclusive.
- `function` and `method` are aliases for `func`/`fn`; `then` is optional after
  `if`/`while` conditions; `otherwise` is an alias for `else`.
- `assert(condition)` fails with `CTX306` when the value is `false`;
  `assert_eq(left, right)` fails when the values differ.
- `try { ... } catch err { ... }` catches runtime errors and explicit
  `throw`/`raise` values. Runtime errors are bound as strings such as
  `CTX301: division by zero`; thrown values keep their original type. An
  uncaught throw is `CTX307`. `catch` may omit the binding name.
- Leaving a `try` block through `return`, `break` or `continue` removes its
  active handler.
- `loop` is `while true`.
- `match value { pattern: block ... else: block }` evaluates `value` once,
  compares it with each literal pattern using the normal equality rules, and
  runs the first matching block. `else` and `_` are the default arm; without a
  match and without a default, the statement has no effect. Patterns are
  literals and do not bind names. Brace and indentation layouts are both
  accepted.
- `x is v`, `x equals v`, `x is equal to v` mean `x == v`.
- `x is not v` means `x != v`.
- `x is greater than v` / `x is more than v` mean `x > v`.
- `x is less than v` means `x < v`.
- `x is at least v` means `x >= v`; `x is at most v` means `x <= v`.
- `&&`, `||`, `!` mean `and`, `or`, `not`.

## Values

Cortex has seven primitive value kinds: null, boolean, integer, float, string,
list, and dictionary. Functions are first-class values but are not printed as
data. M1b adds class, instance, and bound-method objects; they compare by
identity.

- Integers are signed 64-bit. Arithmetic is checked; overflow is `CTX301`.
- Floats are IEEE-754 binary64. `1 / 0` is `CTX301`; float overflow follows
  IEEE-754 and is not an error.
- Strings are UTF-8. Indexing and `len` count Unicode scalar values, not bytes.
- Lists are ordered and mutable. Dictionaries preserve insertion order and are
  mutable. M1a dictionary lookup is a linear scan with value equality.
- `null` is the absence of a value. `input` with no host input yields `null`.

## Truthiness

`false`, `null`, `0`, `0.0`, `""`, `[]`, and `{}` are false. Everything else is
true. `and` and `or` short-circuit and return one of their operands, not a
boolean.

## Evaluation

Expressions evaluate left to right. Function arguments evaluate left to right
before the call. Binary operators evaluate the left operand before the right.
Assignments evaluate the right-hand side, then store into the target. Index and
member targets evaluate the object before the index.

## Scopes

Top-level assignments create globals. Assigning an existing global inside a
function updates that global; a parameter with the same name shadows it, and a
name that is not already global stays local. A name read inside a function
resolves to a local if one exists, otherwise to a global. Unknown names are
`CTX003` at runtime.

Nested functions and lambdas are closures: they capture the enclosing locals
they read or assign by reference (shared cells), so rebinding, counters and
self-recursion work at any depth. A `func` declaration inside a loop, `if` or
other block is `CTX204`.

## Async functions

`async func` compiles to `MakeAsyncFunction`. M1b uses eager futures: the body
runs immediately at call time and its result is wrapped in a `Future`; `await`
unwraps one future level and is the identity for non-futures. There is no
scheduler or rejection state yet. The syntax is stable; the execution model is
not 1.0-final.

## Functions

A function value captures its prototype and arity. Calling with the wrong number
of arguments is `CTX302`. Calls are limited to 1,000 active frames; exceeding the
limit is `CTX303`. A function without an explicit `return` returns `null`.

## Classes

A class body contains only method declarations; any other statement is `CTX204`.
`class Name:` creates a class without a base. `class Name inherit Base:` requires
`Base` to be an existing class; otherwise construction is `CTX302`.

Calling a class creates an instance and runs its `init` method, if one exists,
with `me` bound to the new instance. A class without `init` takes no arguments.
`init` always returns the instance even if the body returns another value.
`me` is a local slot in every method and resolves to the receiver; assigning
`me.field` creates or updates an instance field. Reading a missing field or
method is `CTX304`.

Method lookup walks the class and then its base chain. A subclass method with the
same name overrides the base method. M1b supports single inheritance only; class
bodies cannot contain nested functions, and there is no `super` keyword.

## Loops

`break` and `continue` are legal only inside `while`, `loop`, `for`, or `repeat`;
otherwise the resolver reports `CTX202`. `repeat n` evaluates `n` once, requires a
non-negative integer, and runs the body that many times. `for name in iterable`
iterates lists, strings (Unicode scalar values), and dictionaries (keys in
insertion order). `loop` runs until `break`; use a host timeout to bound it.

## Regular expressions

The standard library exposes three functions backed by the Rust `regex` crate:

- `matches(text, pattern)` returns a boolean.
- `find(text, pattern)` returns the first matching substring, or `null`.
- `replace(text, pattern, replacement)` replaces every match.

An invalid pattern is `CTX305`. Patterns use the `regex` crate syntax.

## Errors

Runtime errors carry a stable code, an English message, an Arabic message, the
source line, and a call stack. `CTX305` reports an invalid regular expression.
The VM never panics on user input. Fuel exhaustion (10 million loop iterations
by default) is `CTX313` rather than a hang.

## Determinism

The same source and host input produce the same output on every supported host.
Dictionary iteration follows insertion order. Floating-point formatting uses the
shortest representation that round-trips.
