# r/rust

**Title:**

```
Cortex: a bytecode VM, tracing GC and bytecode verifier in Rust, with LSP and DAP in the same workspace
```

**Flair:** `showcase` if available.

**Body:**

A language implementation in Rust that ended up being four binaries: the CLI and VM, the LSP
server, the DAP adapter, and the IDE front end. Notes that might be useful to people building
the same thing:

- The verifier runs over the compiled module before execution, so the playground and the
  embedded runner never see unverified bytecode.
- The collector is a tracing GC over VM slots; the awkward part is roots in native frames, which
  is why the FFI surface is narrow.
- Debug info is a side table keyed by bytecode offset, kept separate from the module so the
  verifier can reject a module without dropping its line map.
- Releases ship signed archives: the installer checks SHA-256 and an Ed25519 signature against a
  pinned key in the repository.

Workspace runs `cargo test` for the whole thing in CI, plus clippy and fmt.

Install: `curl -fsSL https://raw.githubusercontent.com/yk445kauod-coder/cortex/main/scripts/install.sh | bash -s -- --add-to-path`

Source: <https://github.com/yk445kauod-coder/cortex>

Happy to answer questions about the verifier or the GC roots.
