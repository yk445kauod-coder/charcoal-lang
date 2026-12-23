# LinkedIn

Most programming languages were designed for English speakers, and Arabic arrived later as a
translation pack. I have been building one where Arabic is part of the grammar.

Cortex is a programming language written in Rust. Arabic letters are identifier characters in the
lexer, error messages exist in both languages with line and column numbers, and the same toolchain
runs on the desktop, on a server and in a browser.

Three things I am proud of, none of which are usual in a first release:

1. **A bytecode verifier.** Nothing runs before it is verified, which is why the browser playground
   is safe to expose publicly.
2. **Tensors inside the language.** f64 / f32 / bf16 / i64, reverse-mode autograd and layers, in
   the runtime rather than a separate library.
3. **Signed releases.** Every archive ships SHA-256 and an Ed25519 signature, and the installer
   checks both against a key pinned in the repository.

It is MIT / Apache-2.0, and the playground needs no installation:
https://yk445kauod-coder.github.io/cortex/playground/

If you teach programming in Arabic, I would value one thing: try it, and tell me which error
message reads wrong.
