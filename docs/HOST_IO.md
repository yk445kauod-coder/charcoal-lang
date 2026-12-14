# Host I/O

CharCoal programs read files, environment variables and arguments, and can
sleep, through the host. The native CLI host uses the real filesystem and
process; the browser (WASM) host reports file I/O as unavailable and returns
`null`/empty for the rest.

## Functions

| Function | Returns | Notes |
| --- | --- | --- |
| `read_file(path)` | string | UTF-8 contents; `CHC311` on failure. |
| `write_file(path, text)` | null | Creates or overwrites; `CHC311` on failure. |
| `file_exists(path)` | bool | True for an existing file. |
| `env(name)` | string or null | Environment variable. |
| `args()` | list | Program arguments after the source file. |
| `sleep(seconds)` | null | Blocks natively; no-op in the browser. |

## CLI

```bash
charcoal run app.coal alpha beta   # args() == ["alpha", "beta"]
```

## Browser

`read_file` and `write_file` raise `CHC311` with "file I/O is not available in
the browser"; `file_exists` is false, `env` is null, `args()` is empty and
`sleep` returns immediately.

## Security

The native host runs with the user's permissions: `read_file` and
`write_file` can touch any path the process can. Do not run untrusted CharCoal
programs without an OS sandbox.

## Implementing a host

Implement `charcoal_vm::Host`. The file, environment, arguments and sleep
methods have defaults (`std::fs`, `std::env`, thread sleep) that a sandboxed
host can override.
