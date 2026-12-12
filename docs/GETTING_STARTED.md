# Getting started

This guide builds a small CharCoal project, runs it, tests it and builds a
standalone executable. See [INSTALLATION.md](INSTALLATION.md) first if the
`charcoal` command is not available.

## Create a project

```bash
charcoal new hello
cd hello
charcoal run
```

`charcoal new` writes:

```text
hello/
  charcoal.toml
  main.coal
```

`main.coal` contains:

```coal
show "Hello from hello!"
```

The manifest names the entry file:

```toml
name = "hello"
version = "0.1.0"
entry = "main.coal"
```

## Run, check and build

```bash
charcoal run          # run the manifest entry
charcoal check        # parse, resolve and verify only
charcoal build        # standalone executable
charcoal build --emit bytecode   # portable .coalc module
```

`run` and `check` also accept a file or a project directory. `check --json`
prints machine-readable diagnostics.

## Language basics

```coal
# Variables
set name to "CharCoal"
count = 3

# Printing
show "Hello, " + name

# Conditionals
if count is greater than 2 {
  show "many"
} else {
  show "few"
}

# Loops
for i from 1 to 3 {
  show i
}

for each item in [10, 20, 30] {
  show item
}

repeat 2 times {
  show "again"
}

set n to 0
while n < 3 {
  n = n + 1
}
```

### Functions

```coal
func add a b {
  return a + b
}

show add(2, 3)
```

Functions are first-class values. Recursion works:

```coal
func fib n {
  if n is less than 2 {
    return n
  }
  return fib(n - 1) + fib(n - 2)
}

show fib(10)
```

### Lists and dictionaries

```coal
set items to [1, 2, 3]
set items to push(items, 4)
show len(items)
show items[0]

set scores to {"ali": 10, "sara": 12}
scores["omar"] = 7
show scores["omar"]
show len(scores)
```

`push` returns a new list; assign it back when you want to keep the change.
Dictionary index assignment mutates the dictionary.

### Classes

```coal
class Person:
  func init name:
    me.name = name

  func greet:
    show "Hi " + me.name

set person to Person("Ali")
person.greet()
```

`me` is the current instance. `init` runs when the class is called. A class
can inherit one base class with `class Dog inherit Animal:`.

### Errors

```coal
try {
  show 10 / 0
} catch error {
  show "caught: " + error
}
```

`throw value` (or `raise value`) raises a value. Uncaught errors print a
bilingual diagnostic with a source line and call stack.

## Modules

Put a module next to `main.coal`:

```coal
# mathx.coal
func square n {
  return n * n
}
```

Import it at the top of `main.coal`:

```coal
use mathx

show square(5)
```

`use` lines must come before statements. Dots select subdirectories:
`use text.case` loads `text/case.coal`. See
[MODULES_AND_PACKAGES.md](MODULES_AND_PACKAGES.md) for the full search order.

## Tests

Create `tests/math_test.coal`:

```coal
assert_eq(1 + 1, 2)
assert(2 * 3 is 6)
```

Run all tests:

```bash
charcoal test
```

Each `.coal` file under `tests/` runs as an independent program. The command
returns a non-zero status if any file fails.

## Studio

```bash
charcoal studio
charcoal studio --project . --port 12002
```

Studio is a native binary with an embedded editor, file tree, problems panel
and package browser. `--no-open` is useful on a remote machine.

## Next steps

- [CLI_REFERENCE.md](CLI_REFERENCE.md) — every command and option.
- [LANGUAGE_SPECIFICATION.md](LANGUAGE_SPECIFICATION.md) — grammar and semantics.
- [MODULES_AND_PACKAGES.md](MODULES_AND_PACKAGES.md) — imports, packages,
  plugins and frameworks.
- [CHARCOAL_1_0_ROADMAP.md](CHARCOAL_1_0_ROADMAP.md) — current release work.
