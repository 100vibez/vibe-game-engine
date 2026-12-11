# REQ-ASSET-014: An asset can be named by a GUID that stays when its file is renamed

| Field | Value |
|---|---|
| ID | REQ-ASSET-014 |
| Area | Assets |
| Priority | Low |
| Status | Proposed |
| Source | Issue #447; line 7 of `docs/decisions/ADR-0013-assets.md`; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-editor` |

## Requirement

A component SHALL be able to name an asset by a GUID, and that name SHALL find the asset after its file was moved or renamed.

## Rationale

A component names an asset by its path. When a file is renamed, every scene that names it has to be changed by hand, and one that is missed shows an asset that failed. `vibe-assets` has a GUID type, a file beside each asset that holds its GUID (`.vmeta`), and a name of the form `asset://guid/<id>`. The editor makes those files when it opens a project, through the registry of `vibe-assets`. Nothing reads a GUID when an asset is loaded.

## Acceptance criteria

1. A field that names an asset accepts a path, as today, and a name with a GUID.
2. A name with a GUID finds the file that has that GUID in the file beside it, under the asset root.
3. After the file is moved or renamed together with the file beside it, the same name finds it, and no scene is changed.
4. A path and a GUID that name the same file are one asset: one handle, and the file is read once (REQ-ASSET-002, REQ-ASSET-004).
5. A GUID that no file under the asset root has makes the asset failed, with an error that names the GUID (REQ-ASSET-008).
6. Two files with the same GUID are an error that names both files.
7. A pack is read by GUID as well as by path (REQ-ASSET-013).
8. A scene that names its assets by path is read as before. No scene is changed by this requirement.

## Verification

Tests named `req_asset_014_*`, with a temporary asset root: one asset named both ways; a file that is renamed between two runs; an unknown GUID; two files with one GUID; the same with a pack.

## Notes

Priority is Low because nothing is broken without it: a path works, and a rename is found as an asset that failed.

Whether the editor writes GUIDs or paths into a scene is a requirement of the editor area and is not set here.

How the engine finds the file of a GUID without reading every `.vmeta` file at start is left to the design. A table that the build step or the editor writes is one way.
