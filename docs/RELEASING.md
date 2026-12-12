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
curl -fLO https://github.com/yk445kauod-coder/charcoal-v3/releases/download/v0.1.0/charcoal-studio-1.0.0-linux-x86_64.tar.gz
curl -fLO https://github.com/yk445kauod-coder/charcoal-v3/releases/download/v0.1.0/charcoal-studio-1.0.0-linux-x86_64.tar.gz.sha256
sha256sum -c charcoal-studio-1.0.0-linux-x86_64.tar.gz.sha256
```

Install with checksum verification:

```bash
bash scripts/install.sh --version 1.0.0
```

## Signing

Generate the release key once:

```bash
charcoal keygen --out .keys
```

Store the contents of `.keys/charcoal-signing.key` in the repository secret
`CHARCOAL_SIGNING_KEY`; publish `.keys/charcoal-signing.pub` so users can pin
it. The release workflow signs every asset when the secret is present and
uploads a matching `.sig` file.

Verify a downloaded asset against the published public key:

```bash
charcoal verify charcoal-studio-1.0.0-linux-x86_64.tar.gz \
  --signature charcoal-studio-1.0.0-linux-x86_64.tar.gz.sig \
  --public-key charcoal-signing.pub
```

SHA-256 checksums remain published for clients that do not have CharCoal
installed. Never publish an asset whose checksum file was generated on a
different machine than the archive without re-verifying the archive bytes.
