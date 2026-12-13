# Debug Adapter Protocol

`charcoal dap` serves the Debug Adapter Protocol over stdin/stdout. It reuses
the same VM debug hook as `charcoal debug` and speaks the standard
`Content-Length` framing.

## Requests

- `initialize` — advertises configuration-done, terminate, pause, conditional
  breakpoints, hit conditions, logpoints, variable editing and expression
  evaluation, then sends `initialized`.
- `launch` — `program` is the `.coal` file; `stopOnEntry` is optional.
- `setBreakpoints` — lines per source file, including imported modules.
  `condition`, `hitCondition` and `logMessage` are supported. Conditions use
  the same expression subset as `evaluate`; hit conditions accept `N`, `>=N`,
  `>N`, `<=N`, `<N` and `%N`. Logpoints emit `console` output without stopping.
- `configurationDone` — starts the VM.
- `threads`, `stackTrace`, `scopes`, `variables`, `evaluate`, `setVariable` —
  inspect and edit the stopped frame. `evaluate` resolves globals, `local_N`
  slots, literals, arithmetic, comparisons and boolean operators.
- `continue`, `next`, `stepIn`, `stepOut` — resume, line-step, step into a
  call, or run until the current frame returns. `pause` stops a running
  program at the next VM instruction poll.
- `disconnect`, `terminate` — stop the session.

Events are `initialized`, `output` (`stdout`/`stderr`/`console`), `stopped`,
`terminated` and `exited`. Sample client exchanges live in
`crates/charcoal-cli/tests/cli.rs`: breakpoints, conditional breakpoints,
logpoints, variable editing, stepping across frames, pause, and breakpoints in
imported modules.

## Example launch configuration

```json
{
  "type": "charcoal",
  "request": "launch",
  "name": "CharCoal: current file",
  "program": "${file}",
  "stopOnEntry": true
}
```

The adapter command is `charcoal dap`. The bundled VS Code extension registers
the `charcoal` debug type and launches that command; any generic DAP client can
use it too.

## Limitations

- `evaluate` does not call functions, index collections or read members; use
  the Variables view for collection contents, or extend the evaluator.
- `setVariable` edits globals and `local_N` slots, but not list/dict elements.
- Watchpoints, `setExpression`, data breakpoints and remote debugging are not
  implemented.
- `input()` returns no value under DAP because the protocol has no stdin
  forwarding yet.
- Local names are not stored in the bytecode format, so Variables shows
  `local_0`, `local_1`, ... rather than source names.
