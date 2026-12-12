# Releasing

Releases are produced from annotated tags by `.github/workflows/release.yml`.

## Before tagging

1. Update `[workspace.package] version` in `Cargo.toml`.
2. Move the changelog entries from `Unreleased` into the new version.
3. Run the full gate:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   bash scripts/m1a-acceptance.sh
   python3 scripts/bench.py --check
   ```

4. Build and smoke-test the package locally:

   ```bash
   SKIP_NPM_INSTALL=1 bash scripts/package-studio.sh
   ```

## Tag and publish

```bash
git tag -a v0.1.0 -m "CharCoal 0.1.0"
git push origin v0.1.0
```

The workflow builds four assets:

```
charcoal-studio-<version>-linux-x86_64.tar.gz
charcoal-studio-<version>-windows-x86_64.tar.gz
charcoal-studio-<version>-macos-arm64.tar.gz
charcoal-studio-<version>-macos-x86_64.tar.gz
```

Each archive has a matching `.sha256` file. The release job attaches all assets
and generates release notes from commits.

## Verification

```bash
curl -fLO https://github.com/yk445kauod-coder/charcoal-v3/releases/download/v0.1.0/charcoal-studio-0.1.0-linux-x86_64.tar.gz
curl -fLO https://github.com/yk445kauod-coder/charcoal-v3/releases/download/v0.1.0/charcoal-studio-0.1.0-linux-x86_64.tar.gz.sha256
sha256sum -c charcoal-studio-0.1.0-linux-x86_64.tar.gz.sha256
```

Install with checksum verification:

```bash
bash scripts/install.sh --version 0.1.0
```

## Signing

- SHA-256 checksums are published now.
- Ed25519 signatures over each archive and a trusted key ring are required
  before the 1.0 gate; see `docs/PACKAGE_REGISTRY.md`.
- Never publish an asset whose checksum file was generated on a different
  machine than the archive without re-verifying the archive bytes.
