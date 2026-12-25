# Cortex error codes

Cortex diagnostics use stable `CTXnnn` codes. Compile-time diagnostics include
a source span; runtime errors include a line number, an English message and an
Arabic message. `cortex run` prints the code as `error[CTXnnn]`.

## Exit and IDE codes

| Code | Meaning | Typical fix |
| --- | --- | --- |
| `CTX000` | Sentinel used by `exit(code)`; not an error. | Inspect the exit status instead. |
| `CTX100` | The IDE runner could not start or finish a program, or the child process failed without a structured diagnostic. | Read the captured stderr and run the file from the CLI. |

A program cannot forge the exit sentinel: `throw "CTX000:42"` and
`throw {"code": "CTX000", "message": "0"}` raise `CTX307` and stay
catchable, so `throw` never sets the process exit status or makes
`cortex test` pass.

## Lexical and syntax errors

| Code | Meaning | Typical fix |
| --- | --- | --- |
| `CTX001` | Lexical error: invalid character, unterminated string/comment, or malformed number. | Close the literal and remove unsupported characters. |
| `CTX002` | Syntax error: unexpected token, missing delimiter, or invalid statement/expression shape. | Check the reported line and the surrounding block. |

## Name and semantic errors

| Code | Meaning | Typical fix |
| --- | --- | --- |
| `CTX003` | Undefined name. | Declare the variable/function/class or fix the spelling. |
| `CTX201` | Duplicate definition: function, class, method, parameter, or method parameter named `me`. | Rename one definition. |
| `CTX202` | `break` or `continue` outside a loop. | Move it inside `while`, `for each`, or `repeat`. |
| `CTX203` | `return` outside a function. | Move it into a function or remove it. |
| `CTX204` | Functions nested too deeply, or a class body contains a non-method statement. | Flatten helper functions; keep only methods in a class body. |

## Runtime errors

| Code | Meaning | Typical fix |
| --- | --- | --- |
| `CTX301` | Integer overflow or a numeric value outside the `i64` range. | Use a float, check bounds, or use `checked` arithmetic helpers. |
| `CTX302` | Invalid argument or value type for a native function. | Pass the documented type and argument count. |
| `CTX303` | Debugger stop requested by the debug hook. | Continue, step, or remove the breakpoint. |
| `CTX304` | Index out of range for a string, tensor, list, or dictionary access. | Check `len()` before indexing. |
| `CTX305` | Invalid regular expression. | Fix the pattern; the detail contains the regex parser message. |
| `CTX306` | Assertion failure from `assert` or `assert_eq`. | Fix the condition or the code under test. |
| `CTX307` | A value was thrown and not caught by a matching handler. | Catch it with `try`/`catch` or avoid the failing operation. |
| `CTX308` | A future was cancelled or awaited after cancellation. | Do not await cancelled work; handle cancellation explicitly. |
| `CTX309` | Async deadlock: pending tasks exist but none can run. | Break the dependency cycle or complete the awaited future. |
| `CTX310` | Heap byte limit exceeded. | Reduce retained data, stream results, or raise the heap limit. |
| `CTX311` | Host or I/O failure: file, process, network, or unsupported host capability. | Check the path, permissions, network state, and sandbox settings. |
| `CTX312` | Call depth above 1,000 frames (stack overflow). | Convert recursion to iteration or reduce recursion depth. |
| `CTX313` | Execution exceeded the wall-clock timeout. | Raise `--timeout SECS`, set `CORTEX_TIMEOUT_SECS`, or disable it with `--no-timeout`. |
| `CTX314` | Live heap object limit exceeded. | Release references, avoid unbounded caches, or raise the object limit. |
| `CTX315` | Template parse, render, loader, or size-limit failure. | Fix the template syntax, keep includes below the template root, and respect the 4 MiB/16 MiB limits. |
| `CTX316` | HTML parse, CSS selector, or size-limit failure. | Fix the selector, keep input below 16 MiB, and run HTML parsing on a non-wasm target. |
| `CTX399` | A native function panicked; the VM caught it and reports the operation. | Treat it as a Cortex bug and report the program with the failing native name. |

## Lint and formatting codes

These are warnings unless a command promotes warnings to errors.

| Code | Meaning | Typical fix |
| --- | --- | --- |
| `CTX900` | CRLF line endings. | Run `cortex fmt` or set the editor to LF. |
| `CTX901` | File does not end with a newline. | Run `cortex fmt`. |
| `CTX902` | Trailing whitespace. | Run `cortex fmt` or enable editor trim-on-save. |
| `CTX903` | Line is longer than 120 characters. | Wrap the expression or extract a helper. |

## See also

- [`CLI_REFERENCE.md`](CLI_REFERENCE.md) for exit codes and command flags.
- [`STANDARD_LIBRARY.md`](STANDARD_LIBRARY.md) for native function contracts.
