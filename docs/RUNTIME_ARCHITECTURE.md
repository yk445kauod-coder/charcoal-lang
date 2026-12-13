# Runtime architecture

CharCoal is a native compiler and stack VM. Source is parsed and compiled to a
compact bytecode module; the verifier checks the module before execution. There
is no AST interpreter in the normal path.

## Pipeline

```text
source
  -> charcoal-syntax      lexer, AST, parser, diagnostics
  -> charcoal-semantic    name resolution
  -> charcoal-bytecode    compiler, verifier, serializer
  -> charcoal-vm          heap, GC, frames, bytecode execution
  -> charcoal-std         native functions
```

`charcoal-engine` sits above the runtime for project work:

- finds the manifest and entry file,
- expands leading `use` imports into one source unit,
- maps combined lines back to their original file,
- runs or checks the result.

`charcoal-runtime` is the host facade used by the CLI, IDE and tests. It
exposes `compile_source`, `run_source` and `run_module`.

## Crates

| Crate | Responsibility |
| --- | --- |
| `charcoal-syntax` | Source maps, tokens, lexer, AST, parser, diagnostics |
| `charcoal-semantic` | Scope and name resolution |
| `charcoal-bytecode` | Opcodes, compiler, verifier, module serialization |
| `charcoal-vm` | Values, heap, GC, frames, execution, fuel |
| `charcoal-std` | Core native functions and limits |
| `charcoal-runtime` | Compile/run facade |
| `charcoal-engine` | Projects, manifests, imports and located diagnostics |
| `charcoal-pkg` | Catalog, packages, lockfile, plugins and frameworks |
| `charcoal-cli` | `charcoal` and `charcoalc` binaries |
| `charcoal-ide` | Axum server plus embedded IDE frontend |
| `charcoal-conformance` | Case loader and runner |
| `charcoal-lsp` | Dependency-free language server over stdio |

## Values and heap

- Scalars (`null`, booleans, integers, floats) are copied.
- Strings, lists, dictionaries, functions, classes, instances, bound methods
  and futures live on a garbage-collected heap.
- The collector traces roots from the VM stack, frames, globals, class tables
  and exception payloads. Cycles are supported.
- Heap objects and strings have configurable budgets; exceeding a budget is a
  runtime error.

## Execution

- Each function has a prototype with arity, local slot count, constants and
  bytecode.
- Calls create a frame with locals and an operand stack.
- `try` installs a handler that records its target and the stack depth at
  entry. Throwing truncates the stack to that depth and transfers to the
  handler.
- `Return` pops the result and unwinds the frame.
- The verifier checks stack effects, constants, locals, jumps, arity, handler
  pairing and handler stack depths before execution.

## Async

Async functions run as cooperative tasks on a single VM scheduler. Calling an
async function allocates a pending future and a task with its own frames and
operand stack; the scheduler runs tasks in FIFO order. `await` suspends the
current task and registers it as a waiter; fulfilling or rejecting the future
wakes the waiter. `cancel(future)` stops the producing task, recursively cancels the
future it was waiting on, and wakes waiters with a cancellation. A pending graph with no runnable task is `CHC309`.

## Diagnostics

Diagnostics carry a code (`CHC...`), an English message, an Arabic message and
a span. The CLI and IDE render the source line, a caret and a stack trace.
Import expansion records line segments so an error in an imported file points
at that file, not at the concatenated unit.

## Limits

- Collection size: 1,000,000 items.
- Text size: 64 MiB.
- VM fuel counts instructions; exhaustion is fatal.
- Heap bytes: 64 MiB by default; exceeding it is `CHC310`.
- Native calls consume fuel proportional to their arguments and results.
- Async deadlock (no runnable task, pending futures): `CHC309`.
- Native regex and long scans currently have no wall-clock cap.
