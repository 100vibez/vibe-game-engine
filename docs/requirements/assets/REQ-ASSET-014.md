# REQ-ASSET-014: An asset can be named by a GUID that stays when its file is renamed

| Field | Value |
|---|---|
| ID | REQ-ASSET-014 |
| Area | Assets |
| Priority | Low |
| Status | Implemented |
| Source | Criteria 1 to 8 accepted by the maintainer on 26 December 2026 (issue #1465). Criterion 6 as changed, and 9 to 11, are added by pull request #1472 and accepted with its merge. Criterion 12 is added by the pull request of step 2 of issue #1465 and accepted with its merge; issue #447; line 7 of `docs/decisions/ADR-0013-assets.md`; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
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
6. Two files with the same GUID are an error that names both files, when such an asset is loaded, when a pack is built, and when the editor scans the project and criterion 13 does not decide.
7. A pack is read by GUID as well as by path (REQ-ASSET-013).
8. A scene that names its assets by path is read as before. No scene is changed by this requirement.
9. Each kind of file that a component of the engine names has a GUID after the editor scanned the project. A `.vmeta` whose file is not there gives an error that says which file is missing.
10. The editor's registry has no entry for a file that is gone.
11. A name can hold the path that the file had when it was written, whatever characters the path has. It is not used to find the file. When the file has another path, one message in the log for each asset says so. It is no warning: the asset is found.
12. The identities under an asset root can be read again while a program runs. All that share the root then find the assets where they are now, and an asset that moved keeps its handle. Nothing reads them again unless it is told to.
13. When the editor reads the content of a project and several files have one GUID, one file keeps it and each other file gets a new one. The file that the open project already knew under the GUID keeps it, or else the only one whose path the scenes give beside the GUID. Nothing else in a `.vmeta` changes, and no scene does. The Console names the files, and says which one keeps the GUID and why. When neither rule decides, no file changes. A game, and the program that packs a project, never write a `.vmeta`.
14. The editor's registry and the engine read the same folders and give each asset the same path, that against the folder of the project. Hidden files and folders and folders with a `CACHEDIR.TAG` are left out. Links are followed, each folder is read once, by its own path before that of a link, and a link to a folder that holds the project is not followed.

## Verification

Tests named `req_asset_014_*`. In `crates/vibe-engine/tests/asset_identity.rs`, with a game on a temporary folder: criteria 1 to 7, and the second sentence of 9; a project is moved about and runs from its files and from its packs. Sounds, fonts, sheets, tiles and surfaces by identity are in `kinds.rs` beside it, and another asset root, no asset root and a pack without a table in `roots.rs`. In `crates/vibe-assets/tests/vmeta_files.rs`: criteria 6, 9 and 10 for the scan. In `crates/vibe-assets/src/identities/tests.rs`: criteria 11 and 12, and the form of a name. In `crates/vibe-assets/src/identities/shared/tests.rs`: a thread reads the table, and a name waits for it. In `crates/vibe-assets/src/asset_folders/tests.rs`: criterion 14; its links are tested on macOS and Linux. In `crates/vibe-editor/src/session/shared_identity/tests.rs`: criterion 13, with a session on a temporary project.

## Notes

The form of a name, when the table is read, and the limits (a browser, a reader of the game's own, kinds of file that only a game knows) are in [ADR-0189](../../decisions/ADR-0189-assets-are-named-by-identity.md).

What the editor writes into a scene is REQ-EDITOR-299.
