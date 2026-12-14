# Security policy

## Supported versions

| Version | Supported |
| --- | --- |
| 3.2.x | yes |
| < 3.2 | no |

## Reporting a vulnerability

Do not open a public issue. Use GitHub private vulnerability reporting
(Security -> Advisories -> Report a vulnerability) or contact the maintainers
privately. We acknowledge within 48 hours and aim to ship a fix within 7 days
for critical and high issues.

## Threat model

Assets: user source code, project files, environment secrets, and release
artifacts.

Trust boundaries:

- The CLI runs with the user's privileges. `charcoal run` is not a sandbox by
  default; pass `--sandbox` (root defaults to the project directory) or
  `--sandbox-root DIR`, or set `CHARCOAL_SANDBOX_ROOT`, to jail `read_file`,
  `write_file` and `file_exists` to a project tree.
- The IDE API binds to `127.0.0.1` by default. Every `/api/*` route except
  `/api/health` and `/api/token` requires the per-session `x-charcoal-token`
  header. Requests with a foreign `Origin`, a non-loopback `Host` (unless
  listed in `CHARCOAL_IDE_HOSTS`), or `Sec-Fetch-Site: cross-site` are
  rejected, including on `/api/run`, even with a valid token. `/api/token`
  only answers same-origin, allowlisted (`CHARCOAL_IDE_ORIGINS`) or loopback
  callers. Local processes running as the user can still read the token; the
  browser origin/host checks are the boundary against web attackers and DNS
  rebinding.
- `/api/run` executes in a child `charcoal` process with
  `CHARCOAL_SANDBOX_ROOT` set to the project root, a 10 second timeout, and a
  `/api/run/stop` endpoint.
- Web/WASM programs have no host file access; browser storage is capped at
  1 MiB per value and grows dynamically.

Attacker capabilities considered: malicious CharCoal source submitted to the
IDE, malicious packages, and network attackers when the IDE is bound to a
non-loopback address.

## Controls

- Fuel and memory limits in the VM (`CHC310` on exhaustion).
- Builtin names cannot be redefined (`CHC312`).
- File I/O jail rejects `..`, absolute escapes, and symlinks that resolve
  outside the sandbox root.
- `cargo-deny` for advisories, licenses and sources; `cargo audit` in CI.
- Fuzzing for the lexer, parser, compiler, bytecode deserializer and VM.
- Signed releases (Ed25519) and SHA-256 checksums when
  `CHARCOAL_SIGNING_KEY` is configured.
- SBOM published with each release.

## Known limitations

- The file jail is a path-level jail, not an OS sandbox (no seccomp or
  namespaces). Treat it as defence in depth, not a hard boundary.
- No external security audit has been published yet; the 10/10 security target
  remains aspirational until one is.
