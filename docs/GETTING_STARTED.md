# Getting started

This guide builds a small Cortex project, runs it, tests it and builds a
standalone executable. See [INSTALLATION.md](INSTALLATION.md) first if the
`cortex` command is not available.

## Create a project

```bash
cortex new hello
cd hello
cortex run
```

`cortex new` writes:

```text
hello/
  cortex.toml
  main.cortex
```

`main.cortex` contains:

```cortex
show "Hello from hello!"
```

The manifest names the entry file:

```toml
name = "hello"
version = "0.1.0"
entry = "main.cortex"
```

## Run, check and build

```bash
cortex run          # run the manifest entry
cortex check        # parse, resolve and verify only
cortex build        # standalone executable
cortex build --emit bytecode   # portable .cortexc module
```

`run` and `check` also accept a file or a project directory. `check --json`
prints machine-readable diagnostics.

## Language basics

```cortex
# Variables
set name to "Cortex"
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

```cortex
func add a b {
  return a + b
}

show add(2, 3)
```

Functions are first-class values. Recursion works:

```cortex
func fib n {
  if n is less than 2 {
    return n
  }
  return fib(n - 1) + fib(n - 2)
}

show fib(10)
```

### Lists and dictionaries

```cortex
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

```cortex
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

```cortex
try {
  show 10 / 0
} catch error {
  show "caught: " + error
}
```

`throw value` (or `raise value`) raises a value. Uncaught errors print a
bilingual diagnostic with a source line and call stack.

## Modules

Put a module next to `main.cortex`:

```cortex
# mathx.cortex
func square n {
  return n * n
}
```

Import it at the top of `main.cortex`:

```cortex
use mathx

show square(5)
```

`use` lines must come before statements. Dots select subdirectories:
`use text.case` loads `text/case.cortex`. See
[MODULES_AND_PACKAGES.md](MODULES_AND_PACKAGES.md) for the full search order.

## Tests

Create `tests/math_test.cortex`:

```cortex
assert_eq(1 + 1, 2)
assert(2 * 3 is 6)
```

Run all tests:

```bash
cortex test
```

Each `.cortex` file under `tests/` runs as an independent program. The command
returns a non-zero status if any file fails.

## IDE

```bash
cortex ide
cortex ide --project . --port 12002
```

IDE is a native binary with an embedded editor, file tree, problems panel
and package browser. `--no-open` is useful on a remote machine.

## Next steps

- [CLI_REFERENCE.md](CLI_REFERENCE.md) — every command and option.
- [LANGUAGE_SPECIFICATION.md](LANGUAGE_SPECIFICATION.md) — grammar and semantics.
- [MODULES_AND_PACKAGES.md](MODULES_AND_PACKAGES.md) — imports, packages,
  plugins and templates.
- [CORTEX_1_0_ROADMAP.md](CORTEX_1_0_ROADMAP.md) — current release work.
