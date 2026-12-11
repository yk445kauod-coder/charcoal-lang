# E++ 3.0 Diagnostics (M1a)

Every diagnostic has a stable code, severity, English text, Arabic text, a
source span, and an optional hint. Codes do not change meaning after release.

| Code | Phase | Meaning |
| --- | --- | --- |
| `EPP001` | lexer | invalid token, bad indentation, or unterminated string |
| `EPP002` | parser | expected token or malformed statement |
| `EPP003` | runtime | unknown name |
| `EPP004` | bytecode | malformed `.eppc` container |
| `EPP005` | verifier | invalid bytecode |
| `EPP201` | resolver | duplicate function/parameter name |
| `EPP202` | resolver | `break`/`continue` outside a loop |
| `EPP203` | resolver | `return` outside a function |
| `EPP204` | compiler/verifier | unsupported construct or invalid prototype |
| `EPP301` | runtime | arithmetic, overflow, division by zero, or fuel exhaustion |
| `EPP302` | runtime | type mismatch or wrong arity |
| `EPP303` | runtime | call-depth limit |
| `EPP304` | runtime | index/key out of range or missing |

Severity is `error` unless a future warning code says otherwise. The CLI prints
`file:line:col: code: message` in the selected language and returns exit `1` for
any error. `--json` prints an array of diagnostic objects with both messages.
