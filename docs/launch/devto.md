# dev.to article

**Title:** What changes when a language treats Arabic as source code, not as a translation

**Tags:** `programming`, `rust`, `languagedesign`, `arabic`

**Cover image:** `docs/assets/social-preview.png`

---

Most software speaks English first and Arabic later. The Arabic shows up as a translation file, a
right-to-left stylesheet, and a font. That works for applications. It does not work for a
programming language, because the parts a learner touches first are the parts a language fixes in
its grammar: identifiers, string literals and error messages.

Cortex is a language I have been building in Rust that puts Arabic in the grammar from the first
commit, next to an unusual second decision: tensors are values in the VM.

## Identifiers, not escapes

The lexer accepts Arabic letters where it accepts Latin letters, so this is a complete program:

```
set اسم to "مرحبا"
show اسم
```

No escaping, no transliteration. The consequence is that every layer above the lexer has to be
UTF-8 correct everywhere: column numbers in the debug info, the LSP positions, and the verifier's
error spans.

## Two message tables, not one format string

An error such as a division by zero is produced by the resolver with a code, a span, and a message
in the source language the program declared. The English text is not the source of truth that
Arabic is formatted from; both are first-class rows in the same table.

The trade-off is maintenance: every new diagnostic needs two rows, and a test enforces both.

## Tensors on the same stack

`tensor_grad(loss, leaf)` returns the gradient of any composed expression, and the layers
(Linear, Conv2d, LayerNorm, Embedding) are ordinary Cortex code. Doing this in the VM rather than beside it means one program expresses a model, and
the GC traces tensor buffers like any other value.

The honest limitation: the autograd core is small. It is not a replacement for PyTorch, and the
standard catalog (100 packages) is young.

## The parts that are usually missing on day one

- A bytecode verifier, so the browser playground can run untrusted modules.
- An LSP server and a DAP adapter in the same workspace as the VM.
- Signed releases: SHA-256 plus Ed25519, checked by the installer against a pinned key.

## Try it

<https://yk445kauod-coder.github.io/cortex/playground/>

<https://github.com/yk445kauod-coder/cortex>

If you work on Arabic tooling, the useful feedback is not "nice" but "this diagnostic reads
wrong". That is the kind of bug I can fix.
