# Security policy

## Supported versions

| Version | Supported |
| --- | --- |
| 4.2.x | yes |
| 4.0.x - 4.1.x | security fixes only |
| < 4.0 | no |

## Reporting a vulnerability

Do not open a public issue. Use GitHub private vulnerability reporting
(Security -> Advisories -> Report a vulnerability) or contact the maintainers
privately. We acknowledge within 48 hours and aim to ship a fix within 7 days
for critical and high issues.

## Threat model

Assets: user source code, project files, environment secrets, and release
artifacts.

Trust boundaries:

- The CLI runs with the user's privileges. `cortex run` is not a sandbox by
  default; pass `--sandbox` (root defaults to the project directory) or
  `--sandbox-root DIR`, or set `CORTEX_SANDBOX_ROOT`, to jail `read_file`,
  `write_file` and `file_exists` to a project tree.
- The IDE API binds to `127.0.0.1` by default. Every `/api/*` route except
  `/api/health` and `/api/token` requires the per-session `x-cortex-token`
  header. Requests with a foreign `Origin`, a non-loopback `Host` (unless
  listed in `CORTEX_IDE_HOSTS`), or `Sec-Fetch-Site: cross-site` are
  rejected, including on `/api/run`, even with a valid token. `/api/token`
  only answers same-origin, allowlisted (`CORTEX_IDE_ORIGINS`) or loopback
  callers. Local processes running as the user can still read the token; the
  browser origin/host checks are the boundary against web attackers and DNS
  rebinding.
- `/api/run` executes in a child `cortex` process with
  `CORTEX_SANDBOX_ROOT` set to the project root, a 10 second timeout, and a
  `/api/run/stop` endpoint.
- Web/WASM programs have no host file access; browser storage is capped at
  1 MiB per value and grows dynamically.

Attacker capabilities considered: malicious Cortex source submitted to the
IDE, malicious packages, and network attackers when the IDE is bound to a
non-loopback address.

## Controls

- Heap and wall-clock limits in the VM. `cortex run` and `cortex repl` accept
  `--heap` and `--timeout`; the TUI, debugger, DAP and IDE child process honour
  `CORTEX_HEAP` and `CORTEX_TIMEOUT_SECS`. `CTX310` reports heap exhaustion and
  `CTX313` reports a timeout.
  Execution has no instruction budget; use `--timeout` or an external CPU
  limit for untrusted code.
- Call depth is capped at 1,000 frames; exceeding it raises `CTX312` stack
  overflow instead of aborting the process.
- File I/O jail rejects `..`, absolute escapes, and symlinks that resolve
  outside the sandbox root.
- `cargo-deny` for advisories, licenses and sources; `cargo audit` in CI.
- Fuzzing for the lexer, parser, compiler, bytecode deserializer and VM,
  including a nightly job that runs 3,600 seconds per target.
- A CI coverage gate at 80% line coverage for the VM, bytecode, syntax and
  runtime crates, and 70% for the workspace, so security-sensitive code cannot
  regress untested.
- `scripts/check-panics.sh` rejects `unwrap`, `todo!` and `unimplemented!` in
  production VM/bytecode code; `expect` must carry an invariant message.
- Signed releases (Ed25519) and SHA-256 checksums when
  `CORTEX_SIGNING_KEY` is configured.
- SBOM published with each release.

## Known limitations

- The file jail is a path-level jail, not an OS sandbox (no seccomp or
  namespaces). Treat it as defence in depth, not a hard boundary.
- No external security audit has been published yet; the 10/10 security target
  remains aspirational until one is.
