# Versioning

Cortex uses [Semantic Versioning 2.0.0](https://semver.org/).

## Policy

- `0.x.y` is development. Minor releases may change or remove behavior.
- `4.0.0` is the current compatibility contract: documented language syntax,
  standard library functions, bytecode format and CLI flags are stable.
- `4.x.y` releases are backward compatible. New features increment `y`; fixes
  increment `y` as well. Breaking changes require `5.0.0`.
- `4.0.0` itself is a breaking rename release: CharCoal source, bytecode,
  package manifests and editor IDs are not compatible. Use `cortex migrate`.
- Pre-releases use `4.1.0-alpha.1`; build metadata uses `4.1.0+build.5`.

`cortex.toml` and framework metadata must contain a SemVer version.
`Manifest::parse` and `Manifest::load` reject values such as `1.2` or `01.2.3`
with an `invalid cortex.toml` error.

## Compatibility surface

| Surface | Stable at 4.0 |
| --- | --- |
| Source syntax and semantics | yes |
| Standard library names and contracts | yes |
| CLI commands and flags | yes |
| Bytecode format (`cortex version --json`) | yes, with a format version |
| Rust crate APIs | no; internal unless documented |
| IDE HTTP API | documented routes only |

## Upgrades

1. Run `cortex version --json` before and after an upgrade.
2. Read `CHANGELOG.md` for breaking changes.
3. Run the project test suite with `cortex test`.
4. Re-run `cortex fmt --check` and `cortex lint` in CI.

The bytecode format is versioned separately. A runtime refuses a module whose
format version it does not support instead of guessing.
