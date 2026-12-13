# Debugger

`charcoal debug` runs a program under a small breakpoint/inspection protocol.
It does not need a DAP client.

```bash
charcoal debug main.coal
charcoal debug --break 12 --break 20 main.coal
charcoal debug --fuel 5000000 main.coal
```

The debugger starts by stepping from the first source line. `--break` may be
repeated; breakpoints are line numbers in the entry file. `--fuel` overrides
the VM execution budget for the session.

## Commands

| Command | Action |
| --- | --- |
| `c` / `continue` | Run until the next breakpoint |
| `n` / `next` / `s` / `step` | Run to the next source line |
| `bt` / `backtrace` | Print the call stack |
| `l` / `locals` | Print the current frame's local slots |
| `g` / `globals` | Print global bindings |
| `p NAME` | Print one global |
| `b LINE` | Add a breakpoint for this session |
| `h` / `help` | Show commands |
| `q` / `quit` | Stop and exit with status `0` |

A pause prints the file and line, the source text, globals, locals and the
operand stack. Local values are shown by slot (`#0`, `#1`, ...) because the
bytecode format does not store local variable names.

## Scope

- The VM checks the hook before every instruction and pauses when the mapped
  source line changes.
- Project imports are expanded before compilation; the line map points back to
  the original file. Breakpoints are matched against the entry file only.
- A debugger stop returns `CHC303`; the CLI treats it as a normal exit.
- The DAP adapter in `charcoal dap` adds conditional breakpoints, hit
  conditions, logpoints, expression evaluation, variable editing, real
  `stepIn`/`stepOut` and `pause` while running.
- Watchpoints and remote debugging remain future work.

## Implementation

`charcoal-vm` exposes `Vm::set_debug_hook` plus read-only snapshots:
`function_name`, `globals_snapshot`, `locals_snapshot`, `stack_snapshot` and
`backtrace`. The hook returns `true` to continue and `false` to stop. Tests in
`crates/charcoal-vm/tests/vm_core.rs` verify line observation and stopping;
`crates/charcoal-cli/tests/cli.rs` runs an interactive breakpoint session.
