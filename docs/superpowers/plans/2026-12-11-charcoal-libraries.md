# CharCoal M2: 100 packages and 1000 library functions

**Goal:** grow the CharCoal library surface from 6 seed packages to 100 installable
packages containing at least 1000 documented functions, all runnable through
`use <package>` in the CLI and CharCoal Studio.

**Architecture:** native primitives in `charcoal-std` (lists, text, math, encoding,
JSON) are the foundation. Pure CharCoal packages are generated from a reviewed
catalog of category templates; each package has a unique prefix so any combination
of imports stays collision-free. `packages/catalog.tsv` is the source of truth for
the IDE catalog, and a build script embeds every package source into `charcoal-ide`.

## Constraints

- English syntax only; Arabic remains documentation/data.
- Every generated function uses only documented language features and native
  primitives, and every package must pass `charcoal check`.
- Package functions are globally namespaced by prefix: `text_basic_upper`.
- No package may require network or filesystem access to pass its smoke test.
- Open-source inspiration is recorded, but implementations are original and
  compatible with the project's MIT/Apache-2.0 license.

## Tasks

- [ ] Add native primitives: list operations, text operations, math, encodings, JSON.
- [ ] Add `packages/catalog.tsv` schema and `scripts/gen_packages.py`.
- [ ] Generate 20 categories x 5 packages x 10 functions = 100 packages / 1000 functions.
- [ ] Replace the IDE's hardcoded package list with the generated catalog.
- [ ] Add `scripts/check-packages.sh` and an integration test importing all packages.
- [ ] Document the catalog, counts, inspiration, and usage.
