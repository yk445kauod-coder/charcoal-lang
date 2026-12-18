# Host I/O

Cortex programs read files, environment variables and arguments, and can
sleep, through the host. The native CLI host uses the real filesystem and
process; the browser (WASM) host reports file I/O as unavailable and returns
`null`/empty for the rest.

## Functions

| Function | Returns | Notes |
| --- | --- | --- |
| `read_file(path)` | string | UTF-8 contents; `CTX311` on failure. |
| `write_file(path, text)` | null | Creates or overwrites; `CTX311` on failure. |
| `read_bytes(path)` | list | Raw bytes as integers in `0..=255`; `CTX311` on failure, 64 MiB cap. |
| `write_bytes(path, bytes)` | null | Writes a list of integers in `0..=255`; `CTX302` for other values. |
| `append_file(path, text)` | null | Creates or appends; `CTX311` on failure. |
| `file_exists(path)` | bool | True for an existing file. |
| `make_dir(path)` | null | Creates one directory; fails if it exists. |
| `make_dir_all(path)` | null | Creates missing parents (`mkdir -p`). |
| `remove_file(path)` | null | Removes one file; `CTX311` on failure. |
| `rename(from, to)` | null | Moves or renames a file; `CTX311` on failure. |
| `copy_file(from, to)` | null | Copies one file; `CTX311` on failure. |
| `path_join(a, b)` | string | Joins with the host separator. |
| `path_dirname(path)` | string | Parent directory, or `""`. |
| `path_basename(path)` | string | Final component, or `""`. |
| `path_ext(path)` | string | Extension without the dot, or `""`. |
| `read_dir(path)` | list | Sorted entry names, dotfiles included; `CTX311` on failure. |
| `stat(path)` | dict | `kind` (`file`/`dir`/`symlink`/`other`), `size` in bytes and `mtime` in Unix seconds; `CTX311` on failure. |
| `env(name)` | string or null | Environment variable. |
| `args()` | list | Program arguments after the source file. |
| `argv0()` | string or null | Invocation path (argv[0]). |
| `process_name()` | string or null | Basename of argv[0] without `.exe`; symlink aliases like `cowthink` are visible. |
| `sleep(seconds)` | null | Blocks natively; no-op in the browser. |

`read_file` and `read_line` strip a leading UTF-8 BOM and convert U+2028/U+2029
to `\n`.

## CLI

```bash
cortex run app.cortex alpha beta   # args() == ["alpha", "beta"]
```

## Browser

`read_file`, `write_file`, `append_file`, `read_dir`, `stat`, `make_dir`,
`make_dir_all`, `remove_file`, `rename` and `copy_file` raise `CTX311` with
"file I/O is not available in the browser"; `file_exists` is false, `env` is
null, `args()` is empty and `sleep` returns immediately. The `path_*` helpers
are pure string operations and work in the browser.

## Security

The native host runs with the user's permissions by default: `read_file`,
`write_file`, `append_file`, `read_dir` and `stat` can touch any path the process
can. `cortex run --sandbox` (or `CORTEX_SANDBOX_ROOT=DIR`) confines those five
file functions to one directory. Absolute paths and `..` escapes are rejected,
and symlinks that resolve outside the root raise `CTX311` with "path escapes the
project sandbox".

`--sandbox` is a filesystem jail only. It does not clear the environment, remove
`env()` access, or disable network-capable hosts. A program confined to a
directory can still read process environment variables. For genuinely untrusted
code, combine `--sandbox` with an empty environment and no network, or run the
process inside a container or VM.

## Implementing a host

Implement `cortex_vm::Host`. The file, environment, arguments and sleep
methods have defaults (`std::fs`, `std::env`, thread sleep) that a sandboxed
host can override.
