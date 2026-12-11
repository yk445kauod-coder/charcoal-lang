# CharCoal 3.0 Semantics (M1a)

This document is normative for M1a. The design document is the authority for
anything not fixed here; `spec/decisions.md` records resolved choices.

## Values

CharCoal has seven value kinds: null, boolean, integer, float, string, list, and
dictionary. Functions are first-class values but are not printed as data.

- Integers are signed 64-bit. Arithmetic is checked; overflow is `CHC301`.
- Floats are IEEE-754 binary64. `1 / 0` is `CHC301`; float overflow follows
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

Top-level assignments create globals. Function parameters and assignments inside
a function create locals. A name read inside a function resolves to a local if
one exists, otherwise to a global. Unknown names are `CHC003` at runtime. M1a has
no closures; a nested function declaration is `CHC204` (reserved for M1b).

## Functions

A function value captures its prototype and arity. Calling with the wrong number
of arguments is `CHC302`. Calls are limited to 1,000 active frames; exceeding the
limit is `CHC303`. A function without an explicit `return` returns `null`.

## Loops

`break` and `continue` are legal only inside `while`, `for`, or `repeat`; otherwise
the resolver reports `CHC202`. `repeat n` evaluates `n` once, requires a
non-negative integer, and runs the body that many times. `for name in iterable`
iterates lists, strings (Unicode scalar values), and dictionaries (keys in
insertion order).

## Errors

Runtime errors carry a stable code, an English message, an Arabic message, the
source line, and a call stack. The VM never panics on user input. Fuel exhaustion
(10 million loop iterations by default) is `CHC301` rather than a hang.

## Determinism

The same source and host input produce the same output on every supported host.
Dictionary iteration follows insertion order. Floating-point formatting uses the
shortest representation that round-trips.
