# Package registry protocol

CharCoal ships a bundled catalog and can also install from a remote registry.
This document defines the protocol; the bundled catalog remains the offline
fallback.

## Names and namespaces

- Package names match `[a-z][a-z0-9_]*`, are at most 64 characters, and are
  case-sensitive.
- Reserved names: `std`, `core`, `charcoal`, `plugin`, `framework`, `test`.
- A package owns one namespace. Two packages cannot provide the same
  top-level function name in one project; the installer rejects the conflict.
- Dotted module names map to directories (`web.http` -> `web/http.coal`).

## Index

A registry exposes a JSON index:

```json
{
  "format": 1,
  "packages": [
    {
      "name": "text_basic",
      "version": "0.1.0",
      "description": "Basic text helpers",
      "checksum": "blake3:...",
      "url": "https://registry.example/packages/text_basic-0.1.0.coal",
      "signature": "hex-ed25519-over-package-bytes",
      "yanked": false
    }
  ]
}
```

`checksum` is BLAKE3 over the exact `.coal` bytes. `signature` is an optional
Ed25519 signature over the package bytes (hex or a signature document). Versions
are immutable; a publisher uploads a new version instead of replacing a
published one. `url` may be absolute or relative to the index directory.
Unknown `format` values are rejected.

A signed registry also publishes `index.json.sig` next to the index. The
signature document is either a JSON object (`algorithm`, `public_key`,
`signature`, `blake3`) or a raw hex Ed25519 signature. With `trusted_keys`
configured in `charcoal.toml`, the client verifies it before parsing the index.

## Install flow

0. With `trusted_keys` configured, fetch `<index>.sig` and verify the index
   signature before parsing it.
1. Resolve exact versions from `charcoal.toml`; ranges are not supported in
   `0.x`.
2. Download the package, verify its BLAKE3 checksum and, when keys are
   configured, its Ed25519 signature before writing it to `packages/`.
3. Verify the manifest name/version against the index entry.
4. Write `charcoal.lock` atomically with the checksum and version, and record
   `packages/<name>.coal.sig` for signed installs.
5. `charcoal pkg verify` re-hashes installed files and re-verifies the `.sig`
   files against the manifest key ring.

The bundled catalog performs steps 1, 3, 4 and 5 locally. Remote installs use:

```bash
charcoal pkg install NAME --registry https://registry.example/index.json
charcoal pkg install NAME --version 1.2.3 --registry https://registry.example/index.json
# or set CHARCOAL_REGISTRY once
CHARCOAL_REGISTRY=https://registry.example/index.json charcoal pkg install NAME
```

Without `--version`, the highest non-yanked version is selected. Downloads are
capped at 8 MiB, must be UTF-8 `.coal` source, and are rejected unless the
BLAKE3 checksum matches the index. Local registries are supported with a
`file:///path/to/index.json` URL. The installed file, manifest and lockfile
are then checked with the same namespace, path and checksum rules as the
bundled catalog.

## Publishing

1. Build and test the package against the current stable CharCoal.
2. Compute the BLAKE3 checksum.
3. Sign the `(name, version, checksum)` tuple with the publisher key.
4. Upload the package, signature and public key fingerprint.
5. The registry rejects duplicate versions, reserved names and names owned by
   another key.

## Signing policy

- Releases and registry packages are signed with Ed25519.
- Signatures cover the archive or package bytes, not just the filename.
- `charcoal keygen`, `charcoal sign` and `charcoal verify` implement Ed25519
  signatures over package or archive bytes, with BLAKE3 checksums and optional
  public-key pinning.
- `charcoal pkg sign`, `trust`, `untrust`, `keys` and `verify` implement a
  manifest key ring. With trusted keys configured, every dependency needs a
  valid `packages/<name>.coal.sig`; unsigned packages remain installable only
  when no keys are configured.
- Release artifacts publish SHA-256 checksums and, when the release secret is
  configured, Ed25519 signatures. The registry client verifies `index.json.sig`
  and per-package signatures automatically when `trusted_keys` is configured;
  key rotation remains an operational policy rather than a missing feature.

## Compatibility

The index `format` is an integer. A client rejects unknown formats instead of
partially parsing them. Adding optional fields is compatible; changing the
meaning of an existing field requires a new format.
