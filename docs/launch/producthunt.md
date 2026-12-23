# Product Hunt

Only publish this if a product page exists and a hunter is ready. Product Hunt rewards a page with
screenshots far more than a repository link.

**Name:** Cortex

**Tagline** (60 characters):

```
A programming language where Arabic is a first-class source language
```

**Description:**

Cortex is a general-purpose programming language written in Rust with a bytecode compiler, a
verifier, a tracing collector and a stack VM, plus the tooling people expect on day one: an LSP
server, a DAP debugger, a desktop IDE and a browser playground.

Two decisions make it different. Tensor values with reverse-mode autograd are part of the
language rather than a library beside it, and Arabic is a real source language: Arabic letters are
identifier characters and every diagnostic exists in both languages.

Releases are signed with Ed25519 and verified by the installer.

**Topics:** Developer Tools, Open Source, Programming, Artificial Intelligence

**First comment:**

I started Cortex because Arabic tooling usually means translating something designed in English,
and because I wanted `tensor_grad` and `show` to live in the same runtime. It is MIT/Apache-2.0 and
the playground runs the real bytecode. Happy to answer anything about the verifier or the GC.
