# Package registry protocol

Cortex ships a bundled catalog and can also install from a remote registry.
This document defines the protocol; the bundled catalog remains the offline
fallback.

## Names and namespaces

- Package names match `[a-z][a-z0-9_]*`, are at most 64 characters, and are
  case-sensitive.
- Reserved names: `std`, `core`, `cortex`, `plugin`, `framework`, `test`.
- A package owns one namespace. Two packages cannot provide the same
  top-level function name in one project; the installer rejects the conflict.
- Dotted module names map to directories (`web.http` -> `web/http.cortex`).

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
      "url": "https://registry.example/packages/text_basic-0.1.0.cortex",
      "signature": "hex-ed25519-over-package-bytes",
      "yanked": false
    }
  ]
}
```

`checksum` is BLAKE3 over the exact `.cortex` bytes. `signature` is an optional
Ed25519 signature over the package bytes (hex or a signature document). Versions
are immutable; a publisher uploads a new version instead of replacing a
published one. `url` may be absolute or relative to the index directory.
Unknown `format` values are rejected.

A signed registry also publishes `index.json.sig` next to the index. The
signature document is either a JSON object (`algorithm`, `public_key`,
`signature`, `blake3`) or a raw hex Ed25519 signature. With a trust root
configured (the user-level store, `CORTEX_TRUSTED_KEYS`, or project
`trusted_keys`), the client verifies it before parsing the index.

## Install flow

0. With a trust root configured, fetch `<index>.sig` and verify the index
   signature before parsing it. The user-level trust root takes precedence over
   project `trusted_keys`.
1. Resolve exact versions from `cortex.toml`; ranges are not supported in
   `0.x`.
2. Download the package, verify its BLAKE3 checksum and, when keys are
   configured, its Ed25519 signature before writing it to `packages/`.
3. Verify the manifest name/version against the index entry.
4. Write `cortex.lock` atomically with the checksum and version, and record
   `packages/<name>.cortex.sig` for signed installs.
5. `cortex pkg verify` re-hashes installed files and re-verifies the `.sig`
   files against the active trust root.

The bundled catalog performs steps 1, 3, 4 and 5 locally. Remote installs use:

```bash
cortex pkg install NAME --registry https://registry.example/index.json
cortex pkg install NAME --version 1.2.3 --registry https://registry.example/index.json
# or set CORTEX_REGISTRY once
CORTEX_REGISTRY=https://registry.example/index.json cortex pkg install NAME
```

Without `--version`, the highest non-yanked version is selected. Downloads are
capped at 8 MiB, must be UTF-8 `.cortex` source, and are rejected unless the
BLAKE3 checksum matches the index. Local registries are supported with a
`file:///path/to/index.json` URL. The installed file, manifest and lockfile
are then checked with the same namespace, path and checksum rules as the
bundled catalog.

## Publishing

1. Build and test the package against the current stable Cortex.
2. Compute the BLAKE3 checksum.
3. Sign the `(name, version, checksum)` tuple with the publisher key.
4. Upload the package, signature and public key fingerprint.
5. The registry rejects duplicate versions, reserved names and names owned by
   another key.

## Signing policy

- Releases and registry packages are signed with Ed25519.
- Signatures cover the archive or package bytes, not just the filename.
- `cortex keygen`, `cortex sign` and `cortex verify` implement Ed25519
  signatures over package or archive bytes, with BLAKE3 checksums and optional
  public-key pinning.
- `cortex pkg sign`, `trust`, `untrust`, `keys` and `verify` implement a
  key ring. With trusted keys configured, every dependency needs a valid
  `packages/<name>.cortex.sig`; unsigned packages remain installable only when
  no keys are configured.
- `cortex pkg trust --global`, `untrust --global` and `keys --global` manage an
  independent user-level trust root at
  `$XDG_CONFIG_HOME/cortex/trusted-keys.txt` (or `CORTEX_TRUSTED_KEYS_FILE`).
  `CORTEX_TRUSTED_KEYS` supplies comma- or whitespace-separated hex keys
  directly. When the global store is non-empty, it replaces project
  `trusted_keys` for registry installs and `pkg verify`, so a package manifest
  cannot choose the keys that verify it.
- Release artifacts publish SHA-256 checksums and, when the release secret is
  configured, Ed25519 signatures. The registry client verifies `index.json.sig`
  and per-package signatures automatically when a trust root is configured;
  key rotation remains an operational policy rather than a missing feature.

## Compatibility

The index `format` is an integer. A client rejects unknown formats instead of
partially parsing them. Adding optional fields is compatible; changing the
meaning of an existing field requires a new format.
