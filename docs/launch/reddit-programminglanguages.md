# r/ProgrammingLanguages

**Title:**

```
Cortex: a bytecode language where native tensors, a tracing GC and Arabic identifiers share one grammar
```

**Flair:** `Discussion` or `Show` depending on what the subreddit offers.

**Body:**

I have been building a language whose VM has tensors as values, with autograd on the same stack
that runs ordinary code. The design decisions worth arguing about:

**1. Tensors are values, not a library.** `show x + y` works when `x` and `y` are matrices, and
`grad` walks the recorded graph. The cost: every value carries a shape check, and the GC has to
trace tensor buffers. The benefit: an expression like a loss function is one program, not a call
into another runtime.

**2. Arabic identifiers are grammar-level, not escapes.** The lexer accepts Arabic letters in
identifiers, and the resolver carries two message tables rather than formatting one English
string. This forced the token model to be UTF-8 aware everywhere, including column numbers in
bytecode debug info.

**3. A bytecode verifier before execution.** The VM will not run a module it cannot verify,
which makes the playground safe to expose without a sandbox process.

**4. Signed releases from the first version.** Installers check SHA-256 and Ed25519.

What I would like feedback on: the cost model for tensor ops in a stack VM (allocating on every
intermediate is the obvious weak point), and whether a second message table per diagnostic is the
right way to do bilingual errors or a maintenance trap.

The playground runs the real bytecode: <https://yk445kauod-coder.github.io/cortex/playground/>
Source: <https://github.com/yk445kauod-coder/cortex>
