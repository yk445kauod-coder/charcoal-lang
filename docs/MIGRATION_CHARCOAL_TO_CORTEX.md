# Migrating from CharCoal to Cortex Lang

Status: **contract only; `cortex migrate` is not implemented yet.**

This guide defines exactly what the migration tool and the rename release must
do. It is written for users of CharCoal `v3.2.4`.

## What changes

| CharCoal | Cortex Lang |
| --- | --- |
| `charcoal run main.coal` | `cortex run main.cortex` |
| `charcoal build` | `cortex build` |
| `charcoal test` | `cortex test` |
| `charcoal pkg` | `cortex pkg` |
| `charcoal doctor` | `cortex doctor` |
| `charcoal dap` | `cortex dap` |
| `main.coal` | `main.cortex` |
| `main.coalc` | `main.cortexc` |
| `charcoal.toml` | `cortex.toml` |
| `charcoal.lock` | `cortex.lock` |
| `CHC###` diagnostics | `CTX###` diagnostics |
| `CHARCOAL_*` environment variables | `CORTEX_*` environment variables |
| `charcoal-signing.pub` | `cortex-signing.pub` |
| VS Code language id `charcoal` | `cortex` |
| DAP type `charcoal` | `cortex` |

## Automatic migration

```bash
cortex migrate .
cortex migrate . --dry-run
cortex migrate . --json report.json
```

The tool walks the given path and rewrites:

- `*.coal` → `*.cortex`;
- `*.coalc` → `*.cortexc`;
- `charcoal.toml` → `cortex.toml`;
- `charcoal.lock` → `cortex.lock`;
- imports and package references that use `.coal`;
- `CHC###` strings in source, tests and configuration;
- `CHARCOAL_*` environment variable references in source and CI files;
- binary names in shell scripts, Makefiles, Dockerfiles and CI files;
- documentation snippets in Markdown and reStructuredText;
- editor settings that use `charcoal` as a language id or DAP type.

It does **not** rewrite:

- `.git/` history;
- `CHANGELOG.md` historical entries;
- migration documents;
- binary files other than known text formats;
- secrets or environment values.

## Report format

`cortex migrate` prints and, with `--json`, writes:

```json
{
  "files_scanned": 120,
  "files_changed": 87,
  "renames": 12,
  "manual_actions": [
    "Update the repository URL in .github/workflows/release.yml",
    "Reinstall the cortex-language VS Code extension"
  ],
  "warnings": [
    "charcoal.toml contains a custom registry URL; review it manually"
  ]
}
```

Exit codes: `0` success, `1` files changed but manual actions remain, `2`
invalid path or unsafe traversal, `3` write failure.

## Compatibility window

If the owner approves a compatibility release:

- `charcoal` may remain as a thin wrapper that prints a deprecation warning and
  forwards to `cortex`;
- `.coal` files may still be read for **one** release;
- `CHC###` diagnostics may be translated to `CTX###` for **one** release;
- the wrapper is removed at the documented sunset date.

Without owner approval, the rename is a hard cut: old binaries and extensions
stop working, and users must run `cortex migrate`.

Proposed sunset: the first minor release after `cortex 1.0.0`, announced in the
release notes and `CHANGELOG.md`.

## Manual actions users must take

1. Install the `cortex` binary or the `cortex-language` editor extension.
2. Run `cortex migrate . --dry-run`, review the report, then run it for real.
3. Update CI images, Dockerfiles and deployment scripts that call `charcoal`.
4. Replace pinned `charcoal-signing.pub` with `cortex-signing.pub` and re-pin
   the new key after verifying its fingerprint.
5. Reopen the workspace so the editor reloads the `cortex` language id.
6. Update saved DAP launch configurations from `"type": "charcoal"` to
   `"type": "cortex"`.

## Verification

```bash
cortex check .
cortex test .
cortex build .
cortex doctor
```

The migration is complete only when those commands pass and a search for the
old identifiers finds them only in migration docs and historical changelogs.
