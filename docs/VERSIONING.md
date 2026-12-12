# Versioning

CharCoal uses [Semantic Versioning 2.0.0](https://semver.org/).

## Policy

- `0.x.y` is development. Minor releases may change or remove behavior.
- `1.0.0` is the compatibility contract: documented language syntax, standard
  library functions, bytecode format and CLI flags are stable.
- `1.x.y` releases are backward compatible. New features increment `y`; fixes
  increment `y` as well. Breaking changes require `2.0.0`.
- Pre-releases use `1.2.0-alpha.1`; build metadata uses `1.2.0+build.5`.

`charcoal.toml` and framework metadata must contain a SemVer version.
`Manifest::parse` and `Manifest::load` reject values such as `1.2` or `01.2.3`
with an `invalid charcoal.toml` error.

## Compatibility surface

| Surface | Stable at 1.0 |
| --- | --- |
| Source syntax and semantics | yes |
| Standard library names and contracts | yes |
| CLI commands and flags | yes |
| Bytecode format (`charcoal version --json`) | yes, with a format version |
| Rust crate APIs | no; internal unless documented |
| Studio HTTP API | documented routes only |

## Upgrades

1. Run `charcoal version --json` before and after an upgrade.
2. Read `CHANGELOG.md` for breaking changes.
3. Run the project test suite with `charcoal test`.
4. Re-run `charcoal fmt --check` and `charcoal lint` in CI.

The bytecode format is versioned separately. A runtime refuses a module whose
format version it does not support instead of guessing.
