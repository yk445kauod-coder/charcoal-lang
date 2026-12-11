# CharCoal 3.0 Diagnostics (M1a)

Every diagnostic has a stable code, severity, English text, Arabic text, a
source span, and an optional hint. Codes do not change meaning after release.

| Code | Phase | Meaning |
| --- | --- | --- |
| `CHC001` | lexer | invalid token, bad indentation, or unterminated string |
| `CHC002` | parser | expected token or malformed statement |
| `CHC003` | runtime | unknown name |
| `CHC004` | bytecode | malformed `.coalc` container |
| `CHC005` | verifier | invalid bytecode |
| `CHC201` | resolver | duplicate function/parameter name |
| `CHC202` | resolver | `break`/`continue` outside a loop |
| `CHC203` | resolver | `return` outside a function |
| `CHC204` | compiler/verifier | unsupported construct or invalid prototype |
| `CHC301` | runtime | arithmetic, overflow, division by zero, or fuel exhaustion |
| `CHC302` | runtime | type mismatch or wrong arity |
| `CHC303` | runtime | call-depth limit |
| `CHC304` | runtime | index/key out of range or missing |
| `CHC305` | runtime | invalid regular expression |

Severity is `error` unless a future warning code says otherwise. The CLI prints
`file:line:col: code: message` in the selected language and returns exit `1` for
any error. `--json` prints an array of diagnostic objects with both messages.
