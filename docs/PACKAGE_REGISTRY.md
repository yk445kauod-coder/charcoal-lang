# Package registry protocol

CharCoal currently ships a bundled catalog. This document defines the protocol
that a remote registry must implement so the local catalog can remain the
offline fallback.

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
      "yanked": false
    }
  ]
}
```

`checksum` is BLAKE3 over the exact `.coal` bytes. Versions are immutable; a
publisher uploads a new version instead of replacing a published one.

## Install flow

1. Resolve exact versions from `charcoal.toml`; ranges are not supported in
   `0.x`.
2. Download the package and verify its BLAKE3 checksum before writing it to
   `packages/`.
3. Verify the manifest name/version against the index entry.
4. Write `charcoal.lock` atomically with the checksum and version.
5. `charcoal pkg verify` re-hashes installed files and reports tampering.

The current implementation already performs steps 1, 3, 4 and 5 against the
bundled catalog; a remote downloader is future work.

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
  configured, Ed25519 signatures. A key-rotation policy and a remote registry
  downloader remain before the 1.0 gate.

## Compatibility

The index `format` is an integer. A client rejects unknown formats instead of
partially parsing them. Adding optional fields is compatible; changing the
meaning of an existing field requires a new format.
