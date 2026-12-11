# REQ-ASSET-002: Two spellings of one path are one asset

| Field | Value |
|---|---|
| ID | REQ-ASSET-002 |
| Area | Assets |
| Priority | Medium |
| Status | Verified |
| Source | Issue #346; decision 2 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-assets` |

## Requirement

The engine SHALL treat two paths that differ only in spelling as the name of one asset.

## Rationale

The maps of the renderer use the text of a path as the key. `a/b.glb` and `./a/b.glb` are two keys, so one file is read and uploaded twice.

## Acceptance criteria

1. These spellings give the same name as `a/b.glb`: `./a/b.glb`, `a//b.glb`, `a/./b.glb`, `a/c/../b.glb` and `a\b.glb`.
2. The case of letters is kept: `a/B.glb` and `a/b.glb` are two names.
3. The name is made from the text alone. The file system is not asked, so a name can be made for a file that does not exist.
4. A `..` that would leave the start of the path is kept: `../a.png` stays `../a.png`.
5. Making the name of a name gives the same name.

## Verification

Tests named `req_asset_002_*` in `crates/vibe-assets/tests/asset_names.rs`, on `AssetPath::new`, one for each criterion. They need no file.

## Notes

Two paths that reach one file through a link of the file system are two names. Criterion 3 is the reason: a name has to work the same for a file in a pack.

A backslash is read as a separator on every platform, so that a scene written on one platform loads on another.

**As built (issue #354).** The name is the type `AssetPath` of `vibe-assets`, which existed and only turned backslashes. The maps of the renderer still had text as their key, and since this issue the text is the file of the name under the asset root, so two spellings are one entry. A handle became the key with REQ-ASSET-004 (issues #365 and #369).

A `..` at the start of an absolute path is dropped: nothing is above the root of the file system.
