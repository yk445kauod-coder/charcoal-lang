# Cortex Diagnostics (M1a)

Every diagnostic has a stable code, severity, English text, Arabic text, a
source span, and an optional hint. Codes do not change meaning after release.

| Code | Phase | Meaning |
| --- | --- | --- |
| `CTX001` | lexer | invalid token, bad indentation, or unterminated string |
| `CTX002` | parser | expected token or malformed statement |
| `CTX003` | runtime | unknown name |
| `CTX004` | reserved | unused; malformed `.cortexc` containers report `CTX204` |
| `CTX005` | reserved | unused; verifier failures report `CTX204` |
| `CTX201` | resolver | duplicate function/parameter name |
| `CTX202` | resolver | `break`/`continue` outside a loop |
| `CTX203` | resolver | `return` outside a function |
| `CTX204` | compiler/verifier | unsupported construct, invalid prototype, malformed bytecode container, or verifier failure |
| `CTX301` | runtime | arithmetic, overflow, or division by zero |
| `CTX302` | runtime | type mismatch or wrong arity |
| `CTX303` | runtime | debugger stop |
| `CTX304` | runtime | index/key out of range or missing |
| `CTX305` | runtime | invalid regular expression |
| `CTX306` | runtime | assertion failed |
| `CTX307` | runtime | uncaught `throw`/`raise` value |
| `CTX308` | runtime | cancelled future |
| `CTX309` | runtime | async deadlock |
| `CTX310` | runtime | heap byte limit exceeded |
| `CTX311` | runtime | host I/O failure |
| `CTX312` | runtime | stack overflow (call depth exceeded) |
| `CTX313` | runtime | wall-clock timeout |
| `CTX314` | runtime | collection, text or heap-object capacity limit exceeded |
| `CTX399` | runtime | internal native error |

Severity is `error` unless a future warning code says otherwise. The CLI prints
a code frame with the file, line, column, source line and caret:

```text
error[CTX301]: division by zero
  --> app.cortex:2:1
   |
  2 | show 1 / 0
   | ^
  = Arabic: قسمة على صفر
  = stack: main
```

Compile-time spans point at the exact token. Runtime diagnostics carry a
`line` field and a `stack` hint because bytecode does not retain column
information. `--json` prints an array of diagnostic objects with both messages.
Exit codes are `0` for success, `1` for user errors, and `2` for tool failures.
