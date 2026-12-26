# REQ-EDITOR-301: An asset can be duplicated in the Assets pane

| Field | Value |
|---|---|
| ID | REQ-EDITOR-301 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1378 |
| Crates | `vibe-editor` |

## Requirement

The Assets pane SHALL make a copy of an asset beside it, as a new asset with an identity of its own, and SHALL change neither the original nor anything that names it.

## Rationale

A copy made in the file manager takes the `.vmeta` along, and two assets with one identity are an error (REQ-ASSET-014). Without the `.vmeta` the import settings are lost.

## Acceptance criteria

1. The menu of an asset has Duplicate, and Ctrl + D (Cmd + D on macOS) does the same for the asset that is selected. With entities selected, the key duplicates these, as before.
2. The copy has the bytes of the file, and a `.vmeta` with a new GUID and otherwise the content of the original's. If the original has none, the copy gets a new one with the defaults of its type.
3. The copy loads by its own identity, also after the project is opened again. Whatever names the original, by identity or by path, still finds the original.
4. No file that was there is changed, moved or removed.
5. The copy of a model names the same buffers and pictures as the original. These are not copied.
6. The copy is in the folder of the original, with the first free number after its name. A name is taken when a file, a folder or a `.vmeta` has it, also when only capital and small letters differ.
7. A scene is copied as it was last saved. The Console says so when it is open with unsaved changes.
8. A copy that is refused, fails or is cancelled leaves nothing in the content. The reason is shown.
9. The copy is then selected and shown in the pane.

## Verification

Tests named `req_editor_301_*`:

| Criterion | How |
|---|---|
| 2 to 8 | `crates/vibe-editor/src/session/duplicate/tests.rs`: every file of the project compared before and after; the identity of the copy and of the original in this session and in a later one; a `.gltf` and a `.glb`; the numbers; a scene with unsaved changes; each refusal; a disk that fails at the settings and at the file, and a content folder on another disk; a cancel, and another project |
| 1, 9 | `crates/vibe-editor/tests/assets/duplicate.rs`: the menu, the key with an asset and with an entity selected, the copy in a search, and a picture of the menu |

## Notes

- A change of a picture that a model shares with its copy shows in both. When one of them moves, the shared files stay (REQ-EDITOR-276, criterion 2).
- The number goes on from one that the name has: a copy of `rock 2.png` is `rock 3.png`.
- It works while a game plays and during a save or a build: no file that these read changes.
- Folders, several files at once, and pointing references at the copy are not in it. Undo is REQ-EDITOR-304.
