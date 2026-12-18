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

String escapes: `\\`, `\"`, `\n`, `\r`, `\t`, `\0`, `\a`, `\xNN`,
`\uXXXX` and `\u{...}` (a Unicode scalar value, e.g. `"\u{1F600}"`). Any other
backslash sequence is `CTX001 unknown escape sequence`, not a silent drop, so a
regex such as `"\d+"` must be written `"\\d+"`.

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

## Coming from another language

| Habit from C/JS/Python/Rust | Cortex form | Diagnostic |
| --- | --- | --- |
| `x += 1`, `a[i] -= 2` | Supported as shorthand for `set x to x + 1` / `a[i] = a[i] - 2` | — |
| `2 ^ 3` | `2 ** 3` | `CTX001` hint: `^` is not exponentiation |
| `bit ^ mask` | `bit_xor(bit, mask)` | `CTX001` hint points at `bit_xor` |
| `a ? b : c` | `if a { b } else { c }` | `CTX001` hint: no ternary |
| `x ?? fallback` | `if x == null { fallback } else { x }` | `CTX001` hint: `??` is not supported |
| `x in list` | Supported for lists, strings and dictionary keys; `x not in list` also works | — |
| `a[1:3]` | Supported for lists and strings, including `a[:3]`, `a[3:]` and negative bounds | — |
| `a === b` | `a == b` | `CTX001` hint: `===` is not an operator |
| `(x) -> x` | `lambda x: x`, or a named `func` | — |
| `/* note */` | `# note` | `CTX001` hint: block comments are unsupported |
| `// note` | `# note`; `//` is floor division, so `1 // note` parses as a division | `CTX003` undefined name — check for a `//` comment |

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
- `lambda x, y: expr` creates an anonymous function; it can be passed
  directly to `map`, `filter`, `reduce`, `sort_by`, `top_k` and friends.
- Nested functions and lambdas are closures: they capture enclosing locals by reference,
  so rebinding, counters and self-recursion work at any depth.
- A `func` may be declared at the top level or directly inside a function.
  Declaring one inside a loop, `if` or other block is `CTX204`; define it
  outside and pass the value in (the factory pattern above), because a
  declaration in a loop body would capture one shared binding. Nesting deeper
  than 64 functions is also `CTX204`.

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

A subclass reuses a base method by calling it through the class value with the
receiver as the first argument:

```cortex
class B inherit A:
  func init x:
    A.init(me, x)        # runs A's init on this instance
    me.extra = x * 2

  func greet:
    return "B+" + A.greet(me)
```

There is no `super` keyword; `Base.method(me, args)` is the supported form.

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

## String interpolation

Prefix a string with `f` to interpolate expressions:

```cortex
name = "Cortex"
count = 3
show f"{name} has {count} items"
show f"""total: {count + 1}"""
```

`{{` and `}}` produce literal braces. Each expression is converted with `str`
and concatenated left to right, so literal braces need no escaping.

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
