# Security

Cortex executes untrusted source and bytecode. The runtime is designed to
fail closed on malformed input and to keep a project inside its own directory.
It is not a sandbox against a hostile operating-system user: a program that is
allowed to run native code or read host files can still do so.

## Trust boundaries

Treat these as untrusted:

- `.cortex` source files and projects from other people,
- `.cortexc` bytecode files,
- package and plugin files in a project,
- HTTP requests to IDE,
- data read from stdin or the network by a program.

The bundled package catalog is compiled into the binary. `pkg install
--registry URL` can also download a package index and package over HTTP(S);
treat those bytes as untrusted until the index checksum and, when
`trusted_keys` is non-empty, the Ed25519 signatures verify.

## Path containment

The engine canonicalizes the project root and rejects any resolved path that
does not start with it. This covers:

- the manifest entry file and `cortex.toml`,
- `use` imports (absolute paths, `..`, and symlinks that escape),
- package files, the `packages/` directory and lockfile paths,
- IDE file reads, writes, creates and deletes,
- test discovery (symlinked test files are skipped).

A symlinked directory inside the project that points outside is rejected after
canonicalization. Path checks are performed before the operation, not only
when the file is opened.

## File I/O sandbox

`read_file`, `write_file`, `file_exists`, `read_dir` and `stat` run with the
process's permissions by default. `cortex run --sandbox` (or
`CORTEX_SANDBOX_ROOT=DIR`) confines them to the project directory: absolute
paths and `..` escapes are rejected, and symlinks that resolve outside the root
raise `CTX311`. `run_process` is disabled under the sandbox (`CTX311`) because
a child process would otherwise escape the jail. The IDE's child-process runner
uses the sandbox. This is opt-in; a plain `cortex run` is not jailed.

## Bytecode

- `.cortexc` files end with a BLAKE3 checksum over the payload. A mismatch is a
  hard error.
- Deserialization bounds every count and length before allocating.
- The verifier checks stack effects, jumps, constants, locals, arity, `main`,
  handler pairing and handler stack depth.
- Deserialized modules are verified before execution; a failed check never
  reaches the VM.
- The checksum detects corruption and accidental modification. It is **not** a
  signature and does not establish who produced a file.

## Resource limits

| Limit | Value |
| --- | --- |
| Live heap objects | 1,000,000 |
| Collection items | 1,000,000 |
| Directory entries (`read_dir`) | 1,000,000 |
| Text bytes | 64 MiB |
| Heap bytes | 64 MiB |
| Call depth | 1,000 frames; exceeding it raises `CTX312` |

Limits raise a runtime error instead of aborting the process. Execution has no
instruction budget, so an infinite loop runs until a `--timeout` or external
CPU limit stops it. Native regex matching and long scans do not have a
wall-clock timeout; a pathological pattern can still consume CPU. Run untrusted programs
with an external CPU and memory limit.

## Integer and encoding safety

- Integer overflow, division by zero and invalid shifts are runtime errors.
- `hex_decode` rejects odd length and non-hex input.
- Text and collection natives check the output size before allocating.
- JSON, base64 and URL helpers return errors instead of panicking on malformed
  input.

## IDE

IDE is a local development server. It binds to `127.0.0.1` by default.
`CORTEX_IDE_HOST` can change the bind address; setting it to `0.0.0.0`
exposes an unauthenticated file and execution API to the network. Only do that
on a trusted network or behind an authenticating proxy.

Cross-origin requests are rejected by default. `CORTEX_IDE_CORS=1` enables
permissive CORS for a local Vite dev server; leave it off otherwise. Do not
expose the server to the public internet. The API can read and write files
inside the opened project and can run project code.

## Packages and plugins

- Manifest dependency and plugin names are restricted to safe characters.
- Plugin paths must stay inside the project.
- `pkg install`, `pkg remove` and `pkg update` validate all dependencies before
  writing, so a failure cannot leave a partial mutation.
- `pkg verify` re-hashes installed files against `cortex.lock` and, when a
  trust root is configured, requires a valid Ed25519 signature for every
  dependency; unsigned or tampered packages fail.
- `pkg sign` writes `<package>.cortex.sig`. `pkg trust`, `untrust` and `keys`
  manage the project manifest key ring; add `--global` to manage the
  user-level trust root at `$XDG_CONFIG_HOME/cortex/trusted-keys.txt` (or
  `CORTEX_TRUSTED_KEYS_FILE`). `CORTEX_TRUSTED_KEYS` supplies keys directly.
- A non-empty global trust root takes precedence over project `trusted_keys`
  for registry installs and `pkg verify`, so a package manifest cannot choose
  its own verification keys.
- Lockfile checksums are integrity checks, not signatures. Registry installs
  verify index and package signatures when trusted keys are configured;
  without keys, checksums still detect corruption but not authorship.

## Reporting

Report a vulnerability privately to the repository maintainers. Include a
minimal source or `.cortexc` file, the command used, the observed behavior and
the expected behavior. Do not include secrets or personal data.
