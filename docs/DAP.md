# Debug Adapter Protocol

`charcoal dap` serves the Debug Adapter Protocol over stdin/stdout. It reuses
the same VM debug hook as `charcoal debug` and speaks the standard
`Content-Length` framing.

## Requests

- `initialize` — advertises `supportsConfigurationDoneRequest` and
  `supportsTerminateRequest`, then sends `initialized`.
- `launch` — `program` is the `.coal` file; `stopOnEntry` is optional.
- `setBreakpoints` — lines per source file, including imported modules.
- `configurationDone` — starts the VM.
- `threads`, `stackTrace`, `scopes`, `variables`, `evaluate` — inspect the
  stopped frame. `evaluate` resolves global names.
- `continue`, `next`, `stepIn`, `stepOut` — resume or line-step.
- `disconnect`, `terminate` — stop the session.

Events are `initialized`, `output` (`stdout`/`stderr`), `stopped`, `terminated`
and `exited`. A sample client exchange lives in
`crates/charcoal-cli/tests/cli.rs` (`dap_stops_at_breakpoints_and_continues`).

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

The adapter command is `charcoal dap`. Any generic DAP client can use it; the
bundled VS Code grammar does not register a debug adapter automatically.

## Limitations

- `stepIn` and `stepOut` behave as line stepping.
- `evaluate` only resolves globals, not arbitrary expressions or locals.
- `setVariable`, conditional breakpoints and `pause` while running are not
  implemented.
- `input()` returns no value under DAP because the protocol has no stdin
  forwarding yet.
