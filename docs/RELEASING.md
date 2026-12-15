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

Each archive has matching `.sha256` and `.sig` files. The release job attaches
all assets and generates release notes from commits. The Linux arm64 and macOS arm64 builds
are cross-compiled; the workflow checks the ELF/Mach-O CPU type and skips the
native smoke test for cross targets. GitHub-hosted arm64 macOS runners are not
available to this repository, so macOS arm64 runtime smoke requires an arm64
Mac; CI only cross-builds and checks the Mach-O architecture.

If GitHub-hosted runners are unavailable (for example, an exhausted Actions
spending limit), the four build artifacts can be downloaded from a successful
build run and published with the GitHub CLI:

```bash
gh release create v1.0.0 artifacts/* \
  --verify-tag --title "CharCoal v1.0.0" --generate-notes
```

## Manual release fallback

When GitHub-hosted runners are unavailable, build and upload the same assets
from a Linux workstation:

```bash
# Rust targets plus Zig for cross-linking
rustup target add x86_64-pc-windows-gnu x86_64-apple-darwin aarch64-apple-darwin aarch64-unknown-linux-gnu
cargo install cargo-zigbuild

cargo zigbuild --release --target x86_64-pc-windows-gnu -p charcoal-cli --bin charcoal
cargo zigbuild --release --target x86_64-pc-windows-gnu -p charcoal-ide -p charcoal-lsp
# repeat for aarch64-unknown-linux-gnu, x86_64-apple-darwin and aarch64-apple-darwin

CHARCOAL_ASSET_SUFFIX=-windows-x86_64 \
CHARCOAL_TARGET=x86_64-pc-windows-gnu \
CHARCOAL_BIN_DIR=target/x86_64-pc-windows-gnu/release \
SKIP_NPM_INSTALL=1 SKIP_NPM_BUILD=1 SKIP_CARGO_BUILD=1 \
bash scripts/package-ide.sh
```

Use `CHARCOAL_ASSET_SUFFIX=-linux-x86_64`, `-linux-aarch64`,
`-macos-x86_64` or `-macos-arm64` for the other targets. Then create the release
and attach every `dist/charcoal-<version>-*` file:

```bash
gh release create v1.0.0 dist/charcoal-1.0.0-* \
  --repo yk445kauod-coder/charcoal-lang \
  --title "CharCoal 1.0.0" --notes-file RELEASE_NOTES.md
```

The archive names are part of the installer contract; do not rename them.

## Verification

```bash
curl -fLO https://github.com/yk445kauod-coder/charcoal-lang/releases/download/v<version>/charcoal-<version>-linux-x86_64.tar.gz
curl -fLO https://github.com/yk445kauod-coder/charcoal-lang/releases/download/v<version>/charcoal-<version>-linux-x86_64.tar.gz.sha256
curl -fLO https://github.com/yk445kauod-coder/charcoal-lang/releases/download/v<version>/charcoal-<version>-linux-x86_64.tar.gz.sig
sha256sum -c charcoal-<version>-linux-x86_64.tar.gz.sha256
```

Install with checksum and signature verification. `install.sh` uses the pinned
`scripts/charcoal-signing.pub` unless `CHARCOAL_SIGNING_PUB` names another
public key:

```bash
bash scripts/install.sh --version 3.2.3
```

For API-based downloads (rate limits or private mirrors), set `GH_TOKEN` (or
`GITHUB_TOKEN`) so the installer can download release assets through the GitHub
API:

```bash
GH_TOKEN=... bash scripts/install.sh --version 3.2.3
```

`install.ps1` accepts `-SigningKey <path>`; without it, it uses
`charcoal-signing.pub` next to the script. The release workflow publishes that
public key as an asset.

## Signing

Generate the release key once:

```bash
charcoal keygen --out .keys
```

Store the contents of `.keys/charcoal-signing.key` in the repository secret
`CHARCOAL_SIGNING_KEY`; commit `.keys/charcoal-signing.pub` as
`scripts/charcoal-signing.pub` so users and installers can pin it. When the key
is rotated, update that file and the release public-key asset together.

The release workflow requires the secret: without it the build job fails
with a clear error instead of publishing unsigned assets. When it is present,
the workflow signs every artifact (archives and checksums) and uploads a
matching `.sig` file.

If the secret is unavailable, dispatch the workflow manually with
`publish=false`; it builds all five targets and uploads unsigned artifacts:

```bash
gh workflow run Release --ref main -f publish=false
```

Sign them locally with `charcoal sign` and attach them with
`gh release upload <tag> <files> --clobber`. Tag pushes still fail closed when
the secret is missing, so a release is never published partially signed.

Verify a downloaded asset against the published public key:

```bash
charcoal verify charcoal-<version>-linux-x86_64.tar.gz \
  --signature charcoal-<version>-linux-x86_64.tar.gz.sig \
  --public-key charcoal-signing.pub
```

SHA-256 checksums remain published for clients that do not have CharCoal
installed. Never publish an asset whose checksum file was generated on a
different machine than the archive without re-verifying the archive bytes.
