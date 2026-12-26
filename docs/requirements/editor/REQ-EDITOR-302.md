# REQ-EDITOR-302: An asset can be deleted to the trash of the system

| Field | Value |
|---|---|
| ID | REQ-EDITOR-302 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1379; [ADR-0209](../../decisions/ADR-0209-deleted-assets-go-to-the-trash-of-the-system.md) |
| Crates | `vibe-editor` |

## Requirement

The Assets pane SHALL move an asset and the files that belong only to it to the trash of the system, after a question that names what uses it, and SHALL leave the project as it was when it cannot.

## Rationale

A file deleted in the file manager leaves its `.vmeta` behind, and nobody hears that a scene used it. The trash keeps a mistake from being final.

## Acceptance criteria

1. The menu of an asset has Delete, and the keys Delete and Backspace do the same for the asset that is selected. With entities selected these keys delete the entities, as before. On Windows the pane does not offer it yet (ADR-0209).
2. The question names every file that uses the asset by its identity or by its path, and where: scenes with their entities, lines of descriptions, settings and code, models with a link to it, and the project that starts with it. It lists the files that cannot be read apart.
3. With the asset go its `.vmeta`, the recovery copy of a scene, and the buffers and pictures in the folder of a model that nothing else uses. The question names these buffers and pictures.
4. Nothing is deleted before the answer. Cancel and Escape change nothing. After the answer the files are in the trash of the system, and no other file is changed.
5. A deletion is refused with the reason while a game plays, during a save, an import, a copy or a build, for a scene that is open, and when what uses the asset has changed since the question.
6. When a file cannot go to the trash, the files that went come back, and the reason is shown. A file that cannot come back is named with the place where it is.

## Verification

Tests named `req_editor_302_*`:

| Criterion | How |
|---|---|
| 2 to 6 | `crates/vibe-editor/src/session/move_asset/tests/delete.rs`, with a folder as the trash: every file of the project compared; the users by identity and by path; models that share files; a model that cannot be read; the start scene, open and closed; each refusal; a failure at the first and at the second file, and one after which a file cannot come back. Not tested: a deletion during a save, an import, a copy or a build (5) |
| 4 | `crates/vibe-editor/src/trash.rs`: the trash of macOS, from which the test takes its file back. `crates/vibe-editor/src/trash/freedesktop.rs`: the folders, records and names of the specification. Not tested: a file on another disk, but for the choice of the folder there |
| 1, 4 | `crates/vibe-editor/tests/assets/delete.rs`: the menu, the keys with an asset and with an entity selected, Cancel, Escape, and a picture of the question |

## Notes

- What used the file is not repaired. A scene shows the missing asset with its path.
- The asset and its `.vmeta` are two files in the trash. Without its `.vmeta` an asset that comes back gets a new identity, and scenes do not find it.
- Folders and several files at once are not in it. Undo is REQ-EDITOR-304.
