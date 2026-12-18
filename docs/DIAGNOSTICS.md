# Diagnostics

The normative table is [`spec/diagnostics.md`](../spec/diagnostics.md). Every
diagnostic carries a stable code, English and Arabic text, a source span and an
optional hint.

| Code | Meaning |
| --- | --- |
| `CTX001` | Lexer error: invalid token, indentation, or unterminated string |
| `CTX002` | Parser error: expected token or malformed statement |
| `CTX003` | Unknown name |
| `CTX004` | Reserved; malformed bytecode containers report `CTX204` |
| `CTX005` | Reserved; verifier failures report `CTX204` |
| `CTX201`–`CTX204` | Resolver/compiler errors; `CTX204` also covers malformed bytecode and verifier failures |
| `CTX301` | Arithmetic error, overflow, or division by zero |
| `CTX302` | Type mismatch or wrong arity |
| `CTX303` | Debugger stop |
| `CTX304` | Index or key out of range |
| `CTX305` | Invalid regular expression |
| `CTX306` | Assertion failed |
| `CTX307` | Uncaught `throw` / `raise` value |
| `CTX308` | Cancelled future |
| `CTX309` | Async deadlock |
| `CTX310` | Heap byte limit exceeded; the message includes the limit and `--heap` |
| `CTX311` | Host I/O failure |
| `CTX312` | Stack overflow: call depth exceeded |
| `CTX313` | Wall-clock timeout; the message names the active limit |
| `CTX314` | Collection, text, or heap-object capacity limit exceeded; the message names the limit |
| `CTX399` | Internal native error |

Timeouts are `CTX313`, not `CTX301`. Integer overflow and division by zero
remain `CTX301`, so a caller can distinguish a retryable deadline from a
programming error without matching message text.
