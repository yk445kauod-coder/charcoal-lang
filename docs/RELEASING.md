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
   SKIP_NPM_INSTALL=1 bash scripts/package-ide.sh
   ```

## Tag and publish

```bash
git tag -a v1.0.0 -m "CharCoal 1.0.0"
git push origin v1.0.0
```

The workflow builds five targets:

```
charcoal-<version>-linux-x86_64.tar.gz   (+ .zip)
charcoal-<version>-linux-aarch64.tar.gz  (+ .zip)
charcoal-<version>-windows-x86_64.tar.gz (+ .zip)
charcoal-<version>-macos-arm64.tar.gz    (+ .zip)
charcoal-<version>-macos-x86_64.tar.gz   (+ .zip)
```

Every archive contains `bin/charcoal`, `bin/charcoal-ide`, `bin/charcoal-lsp`,
the documentation, `install.sh`/`uninstall.sh` and
`install.ps1`/`uninstall.ps1`. The installers support an explicit add-to-PATH
option (`--add-to-path` on Unix, `-AddToPath` on Windows).

Each archive has a matching `.sha256` file. The release job attaches all assets
and generates release notes from commits. The Linux arm64 and macOS arm64 builds
are cross-compiled; the workflow checks the ELF/Mach-O CPU type and skips the
native smoke test for cross targets.

If GitHub-hosted runners are unavailable (for example, an exhausted Actions
spending limit), the four build artifacts can be downloaded from a successful
build run and published with the GitHub CLI:

```bash
gh release create v1.0.0 artifacts/* \
  --verify-tag --title "CharCoal v1.0.0" --generate-notes
```

## Verification

```bash
curl -fLO https://github.com/yk445kauod-coder/charcoal-lang/releases/download/v<version>/charcoal-<version>-linux-x86_64.tar.gz
curl -fLO https://github.com/yk445kauod-coder/charcoal-lang/releases/download/v<version>/charcoal-<version>-linux-x86_64.tar.gz.sha256
sha256sum -c charcoal-<version>-linux-x86_64.tar.gz.sha256
```

Install with checksum verification:

```bash
bash scripts/install.sh --version 1.0.0
```

For the private repository, set `GH_TOKEN` (or `GITHUB_TOKEN`) so the installer
can download release assets through the GitHub API:

```bash
GH_TOKEN=... bash scripts/install.sh --version 1.0.0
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
charcoal verify charcoal-<version>-linux-x86_64.tar.gz \
  --signature charcoal-<version>-linux-x86_64.tar.gz.sig \
  --public-key charcoal-signing.pub
```

SHA-256 checksums remain published for clients that do not have CharCoal
installed. Never publish an asset whose checksum file was generated on a
different machine than the archive without re-verifying the archive bytes.
