# Announcement (GitHub Discussions, "Announcements")

The token used by the automation cannot create discussions (the API returns
`Resource not accessible by integration`), so paste this one by hand.

**Title:** Cortex v4.2.7 - a language with a verifier, native tensors and Arabic as source

---

Cortex v4.2.7 is out, and this is the first announcement since the toolchain became complete
enough to use end to end.

## What it is

A general-purpose programming language in Rust: UTF-8 lexer, hand-written parser, resolver,
bytecode compiler, bytecode **verifier**, and a stack VM with a tracing collector. Around it:
an LSP server, a DAP debugger, a desktop IDE, and a browser playground that runs the same
bytecode.

Arabic is a first-class source language. Arabic letters are identifier characters, and every
diagnostic from the resolver onwards exists in English and Arabic with line and column numbers.

Tensors are values in the runtime: `f64`/`f32`/`bf16`/`i64`, reverse-mode autograd, and layers
(Linear, Conv2d, LayerNorm, Embedding) written in Cortex itself. `tensor_grad(loss, leaf)`
returns the gradient of any composed expression.

## Try it in ten seconds

<https://yk445kauod-coder.github.io/cortex/playground/>

```
show "Hello, Cortex!"
set اسم to "مرحبا"
show اسم
```

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/yk445kauod-coder/cortex/main/scripts/install.sh | bash -s -- --add-to-path
```

Windows: `scripts/install.ps1 -AddToPath`. Both check the archive's SHA-256 **and** its Ed25519
signature against a key pinned in the repository.

## What is still rough

- The standard catalog is 100 packages, and it is young.
- The autograd core is small. It is not a replacement for PyTorch.
- Arabic diagnostics are complete; Arabic documentation lags behind the English.

## Where a contribution helps most

1. Anything that breaks on your machine; open an issue with the command and the output.
2. Arabic error messages that read badly to a native speaker.
3. Tensor ops that allocate too much in the VM. The cost model is the known weak point.
