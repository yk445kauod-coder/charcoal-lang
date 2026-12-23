# X thread

Attach `docs/assets/social-preview.png` to post 1.

**1/6**

I have been building a programming language for two years. Today it has native tensors, its own
bytecode verifier, an LSP, a debugger and a playground that runs in the browser.

It is called Cortex. Arabic is a first-class source language, not a translation layer.

**2/6**

The runtime is a bytecode compiler + verifier + stack VM written in Rust, with a tracing GC.
Nothing runs before it verifies. That is also why the playground can exist at all: it never sees
bytecode that has not passed the verifier.

**3/6**

Tensors are values in the VM, not a library next to it:

f64 / f32 / bf16 / i64 tensors, reverse-mode autograd, Linear, Conv2d, LayerNorm
and Embedding -- inside the language, not a library next to it. `tensor_grad(loss, leaf)`
returns the gradient of any composed expression.

**4/6**

The Arabic part is not a skin:

```
set اسم to "مرحبا"
show اسم
```

Arabic letters are identifier characters in the lexer, and every diagnostic from the resolver
onwards exists in both languages, with line and column.

**5/6**

Releases are signed. The installer checks SHA-256 and an Ed25519 signature against a key pinned
in the repo, so a mirror cannot hand you a different binary.

**6/6**

Try it without installing anything:
https://yk445kauod-coder.github.io/cortex/playground/

Source, MIT / Apache-2.0:
https://github.com/yk445kauod-coder/cortex

What I want most: the first thing that breaks for you.
