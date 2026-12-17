# Language reference

This is a practical summary. [LANGUAGE_SPECIFICATION.md](LANGUAGE_SPECIFICATION.md)
is the normative description, including edge cases and known limitations.

## Source and comments

- UTF-8 source; English keywords are case-sensitive.
- `#` starts a line comment.
- Indentation or braces may delimit blocks; do not mix tabs and spaces in one
  indent prefix.

## Values

| Kind | Notes |
| --- | --- |
| `null` | Absence of a value |
| boolean | `true`, `false` |
| integer | Checked signed 64-bit; `0x`/`0b`/`0o` prefixes and `_` separators; overflow is `CTX301` |
| float | IEEE-754 binary64; decimal exponents (`1e3`, `1.5e-2`) and `_` separators |
| string | Immutable UTF-8; indexing counts scalar values |
| list | Ordered and mutable |
| dictionary | Insertion-ordered and mutable |
| function, class, instance, bound method | First-class values |
| future | Async task result |

`false`, `null`, `0`, `0.0`, `""`, `[]` and `{}` are false; everything else is
true.

## Operators

From lowest to highest precedence:

1. `or`, `||`
2. `and`, `&&`
3. `not`, `!`
4. `==`, `!=`, `<`, `<=`, `>`, `>=` and natural-language comparisons
5. `+`, `-`
6. `*`, `/`, `//`, `%`
7. unary `-`
8. `**` (right-associative)
9. calls, indexing and member access

- `/` always returns a float; `//` is floor division.
- Comparison chains evaluate each operand once and short-circuit.
- `not a == b` means `not (a == b)`.
- `*` repeats text when one operand is text and the other is an integer
  (`"ab" * 3`); the count is capped at 1,000,000 and the result at 64 MiB.
- Lists and dictionaries compare structurally with a cycle guard. Classes,
  instances, functions and bound methods compare by identity.
- NaN follows IEEE 754: every ordering comparison (`<`, `<=`, `>`, `>=`) is
  false, `nan == nan` is false and `nan != nan` is true. `round`, `floor` and
  `ceil` return NaN rather than zero. Use `is_nan(x)`, `is_finite(x)` and
  `is_infinite(x)` to test a float; they return false for non-floats.
- `1 / 0`, `0 ** -1` and `x % 0` raise `CTX301` division by zero. Infinite
  values can still be produced by overflow, for example `1e308 * 10`.

## Statements

```cortex
set name to "value"
name = "value"
x += 1        # same as: x = x + 1
a[i] -= 2     # same as: a[i] = a[i] - 2
d["k"] *= 3   # same as: d["k"] = d["k"] * 3
show name
input name
pass

if condition {
  show "yes"
} else {
  show "no"
}

while condition {
  break
}

repeat 3 times {
  continue
}

for i from 1 to 3 {
  show i
}

for each item in items {
  show item
}
```

`+=`, `-=`, `*=`, `/=`, `//=`, `%=` and `**=` are parser sugar for the
corresponding binary operator and assignment. They work on names, indexes and
members; the target expression is evaluated once for the read and once for the
write.

Natural-language aliases such as `is`, `is not`, `is greater than`,
`at most`, `then` and `otherwise` are accepted. `elif` is an alias for
`else if`.

### Match

`match` compares one value against literal patterns and runs the first arm
that matches. The subject is evaluated once. `else` or `_` is the default arm.

```cortex
match command {
  "start": show "starting"
  "stop": show "stopping"
  else: show "unknown command"
}
```

Indentation is also accepted:

```cortex
match status:
  200:
    show "ok"
  404:
    show "missing"
  else:
    show "error"
```

Patterns are integer, float, string, `true`, `false` and `null` literals.
Negative numbers are allowed. Without a matching arm and without `else`,
the statement does nothing.

## Functions

```cortex
func add a b {
  return a + b
}
```

- Parameters are positional; calls check arity.
- Functions are first-class.
- Nested functions are closures: they capture enclosing locals by reference,
  so rebinding, counters and self-recursion work at any depth.
- Top-level declarations must be at the top level; nesting deeper than 64 is
  `CTX204`.

```cortex
func make_adder n {
  func add x {
    return n + x
  }
  return add
}

show make_adder(5)(3)
```

## Classes

```cortex
class Animal:
  func init name:
    me.name = name

  func speak:
    return "..."

class Dog inherit Animal:
  func speak:
    return "woof"
```

`me` is the receiver. `init` runs when the class is called. A class inherits
from at most one base. Classes, instances and methods are first-class values.

## Exceptions

```cortex
try {
  risky()
} catch error {
  show error
}

throw "problem"
raise "problem"
```

`throw` and `raise` are synonyms. `try` catches a thrown value. Uncaught
errors produce a bilingual diagnostic with a source location and call stack.

## Async

```cortex
async func load:
  return 42

set value to await load()
```

Async functions are scheduled cooperatively: calling one returns a pending
future immediately, and `await` suspends the caller until the task finishes.
Errors reject the future and are rethrown by `await`; `cancel(future)` stops a
pending task and the future it is waiting on, and `pending()` creates a future
that only `cancel` can settle.
Calling an async function without `await` is allowed; queued tasks run after
`main` returns. `await` is legal at the top level and inside async functions,
not inside synchronous functions.

## Modules

`use name` at the top of a file expands another module before compilation.
Dots map to directories (`use text.case` loads `text/case.cortex`). See
[MODULES_AND_PACKAGES.md](MODULES_AND_PACKAGES.md).

## Limits

- Integer overflow and division by zero raise `CTX301`.
- Collections are capped at 1,000,000 items.
- Text values are capped at 64 MiB.
- The VM has heap-object and string budgets.
- `input` and `read_line()` read real stdin in CLI project runs
  (`cortex run`, `cortex run main.cortex`) and standalone builds; the REPL
  and IDE capture input instead. `input` may also be a parameter name and an
  expression identifier.


## Building text in loops

Use a text builder instead of `acc = acc + line`, which copies the whole string
on every iteration:

```cortex
b = text_builder()
for line in lines {
  push_str(b, line)
  push_str(b, "\n")
}
out = builder_text(b)
```
