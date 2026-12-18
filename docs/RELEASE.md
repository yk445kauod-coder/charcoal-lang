# Release process

This is the only supported release path. A release is complete when every
checkbox below has an attached command result, not when CI turns green.

## Preconditions

1. `main` is clean and `git fetch origin main` shows no divergence.
2. The release commit has a green full CI run: `test`, `coverage`, `perf`,
   `fuzz-build`, `fuzz-smoke`, `cross-platform` on Linux/macOS/Windows,
   `sbom`, `deny`, `secret-scan`, `audit`, `web-e2e`, `gpu-kernels`.
3. `CHANGELOG.md` has a dated section with explicit `### Fixed` entries for
   every user-visible defect, naming the regression tests.
4. `Cargo.toml` `workspace.package.version` and `README.md` name the release.
5. `bash scripts/check-vm-construction.sh` and `bash scripts/check-panics.sh`
   pass.
6. `bash scripts/coverage.sh` passes; VM/bytecode/syntax/runtime must stay at
   or above 80% line coverage and the workspace at or above 70%.
7. `CORTEX_SKIP_CLEAN=1 bash scripts/m1a-acceptance.sh` passes.
8. `docs/DEFECTS.md` shows zero open P0/P1 defects for the current release.

## Build, sign, publish

The tag workflow is `.github/workflows/release.yml`; it builds five targets,
signs every asset with Ed25519, writes SHA-256 files, verifies the signatures,
and publishes the GitHub release. Never upload unsigned binaries.

```bash
git tag -a vX.Y.Z -m "Cortex X.Y.Z" <green-commit>
git push origin vX.Y.Z
GH_TOKEN="$GITHUB_TOKEN" gh run watch <run-id> --exit-status
```

The workflow requires the `CORTEX_SIGNING_KEY` (or legacy
`CHARCOAL_SIGNING_KEY`) repository secret. If it is missing, the build fails
at `Require signing key`; that is intentional.

## Verify the published release

```bash
mkdir -p /tmp/cortex-assets
GH_TOKEN="$GITHUB_TOKEN" gh release download vX.Y.Z \
  --repo yk445kauod-coder/charcoal-lang \
  --pattern '*.tar.gz' --pattern '*.tar.gz.sig' \
  --pattern '*.tar.gz.sha256' --pattern 'cortex-signing.pub' \
  --dir /tmp/cortex-assets

cd /tmp/cortex-assets
for f in *.tar.gz; do
  sha256sum -c "$f.sha256"
  cortex verify "$f" --signature "$f.sig" --public-key cortex-signing.pub
done

rm -rf /tmp/cortex-install
GH_TOKEN="$GITHUB_TOKEN" bash scripts/install.sh \
  --version X.Y.Z --prefix /tmp/cortex-install --no-add-to-path
/tmp/cortex-install/bin/cortex version --json
```

Expected assets per target: `.tar.gz`, `.zip`, `.sha256`, `.sha256.sig`,
`.sig`, plus `cortex-signing.pub` once. For 4.2.2 that is 41 assets.

## Post-check

- `cortex version --json` reports the release version and bytecode format.
- Run the regression contract: debug/DAP stdlib and `for ... from`, REPL
  state/error/recursion, tokenizer Arabic/Latin/emoji round-trip, finetune
  base/LoRA/total, IDE `/api/*` auth and real `CTX` diagnostics, sandbox
  traversal, LSP/DAP handshake, AI train -> generate -> eval -> quantize ->
  finetune -> rag -> serve, package sign/trust/verify.
- Record the run ID, asset count, signature verification output, install
  prefix and host in the release notes.

## Rollback

Keep the previous version installed side by side; the installer writes
`PREFIX/lib/cortex-X.Y.Z` and only replaces `PREFIX/bin` links.

```bash
bash scripts/install.sh --version X.Y.(Z-1) --prefix "$PREFIX"
"$PREFIX/bin/cortex" version --json
```

If a release is broken, delete the GitHub release and tag, publish a fixed
patch, and post a known-issues note. Never overwrite an existing tag.

## Hotfix policy

- A P0 defect (security, data loss, release blocker) gets a patch release
  within 48 hours of confirmation.
- The hotfix branches from the latest release tag, contains only the fix and
  its regression test, and goes through the same gates.
- Security fixes ship with a CVE/severity note when applicable; do not wait
  for the next minor release.
- Every hotfix updates `CHANGELOG.md` under a new dated patch section.

## Deprecation policy

- Announce deprecations one minor release before removal.
- Keep the old flag/command working for that release and print a warning that
  names the replacement.
- Remove only in a major release; document the migration in `CHANGELOG.md`
  and the relevant `docs/` page.
- Language syntax follows the conformance suite: a behavior change adds a
  conformance case before it ships.

## 4.2.5 evidence

- Tag `v4.2.5` at `22a91e5`; release run `50313740963` green on all five
  targets and the publish job.
- 41 assets published, including `.sig`, `.sha256` and `.sha256.sig` for every
  target.
- `cortex-4.2.5-linux-x86_64.tar.gz` passes `sha256sum -c` and `cortex verify`
  with `cortex-signing.pub` (blake3
  `8e4d249243677e0b79c513408e9fa85bf2d8f2b396a5a1d0451bcd88195bfaf6`).
- `scripts/install.sh --version 4.2.5` installs to `/tmp/cortex-install`;
  `cortex version --json` reports `4.2.5`, bytecode format `1`.
- Release-binary gates on linux-x86_64: `--timeout 1` stops `sleep(3)` with
  `CTX301` at ~1.0 s and prints the 80% warning; `cortex test
  --test-timeout 1` fails a sleeping test at ~1.0 s; the four-argument
  `http_listen` serves requests; `fmt --indent` preserves strings, escapes and
  comments; `code --png` writes a 900x560 PNG; `--stack` reports `CTX312`.
- Parser leak guard: 1,000,000 parses keep RSS growth under 8 MB. Full-hour
  fuzz runs are tracked in #53; the 300-second parser, tokenizer and VM runs
  are green.

## 4.2.2 evidence

- Tag `v4.2.2` at `cd0c30b`; CI run `50081875117` green on all jobs.
- `cargo test --workspace` at the 4.2.2 baseline: 481 passed, 0 failed.
- Coverage at the 4.2.2 baseline: VM 80.15%, bytecode 83.94%, syntax 87.90%,
  runtime 90.03%, workspace 71.74%; `scripts/coverage.sh` passes.
- Release run `50088205864` green; 41 assets published, including `.sig`,
  `.sha256` and `.sha256.sig` for all five targets.
- All five `.tar.gz` archives pass `sha256sum -c` and `cortex verify` with
  `cortex-signing.pub`.
- `install.sh --version 4.2.2` installs `cortex 4.2.2` on linux-x86_64.

## 4.2.1 evidence

- Tag `v4.2.1` at `3737bd7`; CI run `49916563347` green on all jobs.
- `cargo test --workspace` at the 4.2.1 baseline: 474 passed, 0 failed.
- Coverage at the 4.2.1 baseline: VM 80.32%, bytecode 83.94%, syntax 87.90%,
  runtime 90.00%, workspace 71.78%; `scripts/coverage.sh` enforces the floors.
- Panic gate, 67 conformance cases and the IDE browser E2E pass; nightly fuzzing covers parser, VM
  and tokenizer.
- Release run `49921236021` green; 41 assets published, including
  `.sig`, `.sha256` and `.sha256.sig` for all five targets.
- All five `.tar.gz` archives pass `sha256sum -c` and `cortex verify` with
  `cortex-signing.pub`.
- `install.sh --version 4.2.1` installs `cortex 4.2.1` on linux-x86_64.
