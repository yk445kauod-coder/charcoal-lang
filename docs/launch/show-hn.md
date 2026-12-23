# Hacker News

**Title** (79 characters):

```
Show HN: Cortex - a programming language with tensors and Arabic as source
```

**URL:** <https://github.com/yk445kauod-coder/cortex>

**First comment to post immediately after submitting:**

Hi HN. I built Cortex because two things I wanted did not exist in one toolchain: native
tensor and autograd support in the language runtime itself, and Arabic that is a real source
language rather than a translation layer.

The implementation is a UTF-8 lexer, hand-written parser, resolver, bytecode compiler, bytecode
verifier and stack VM in Rust, with a tracing collector. On top of the VM: an LSP server, a DAP
debugger, a desktop IDE and a browser playground that runs the same bytecode.

`show "Hello, Cortex!"` is a complete program. Arabic names are ordinary names, so this is valid:

```
set اسم to "مرحبا"
show اسم
```

and every diagnostic from the resolver onwards exists in both languages.

Releases are signed: the installers verify SHA-256 and an Ed25519 signature against a pinned
public key, so a mirror cannot hand you a different binary.

What is rough: the standard catalog is young (100 packages) and the ML work is a small autograd
core, not a replacement for PyTorch. The Arabic diagnostics are complete but the Arabic docs lag
behind the English ones.

I would rather hear where it breaks for you than where it impresses you. The playground needs no
install: <https://yk445kauod-coder.github.io/cortex/playground/>

**Answers to prepare before posting** (write them down, do not improvise):

- *Why not just use Python?* The GC, the VM and the tensor ops are one design, so `grad` is not a
  library bolted onto a bytecode language; the cost is that neither half is as mature as the
  ecosystem it competes with.
- *Why Arabic first?* Because identifiers, strings and diagnostics are the parts a learner hits
  first, and bolting them on later changes the grammar.
- *How big is it?* Answer with real numbers from `git ls-files | wc -l` and the release notes, not
  from memory.
