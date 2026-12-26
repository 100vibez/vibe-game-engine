# REQ-EDITOR-276: References follow a file renamed or moved in the Assets pane

| Field | Value |
|---|---|
| ID | REQ-EDITOR-276 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | [Issue #932](https://github.com/100vibez/vibe-game-engine/issues/932), [maintainer acceptance, 20 December 2026](https://github.com/100vibez/vibe-game-engine/issues/932#issuecomment-7880487472) |
| Crates | `vibe-editor`, `vibe-assets`, `vibe-scene`, `vibe-engine` |

Rewritten on 26 December 2026 with [ADR-0142](../../decisions/ADR-0142-moving-an-asset-and-its-references.md), since scenes name assets by identity ([ADR-0189](../../decisions/ADR-0189-assets-are-named-by-identity.md)). The text before is in the history of this file.

## Requirement

When a person renames or moves an asset file in the Assets pane, the editor SHALL keep its identity, and with it every reference by identity. It SHALL say beforehand what names the file by its path.

## Rationale

A person tidies a project after it has grown. A file that is moved outside the editor leaves its `.vmeta` behind, and with it its identity: the scenes lose the asset. Another file at the old path makes the mistake harder to see.

## Acceptance criteria

1. **The file.** The file and its `.vmeta` get the new path, and their bytes stay. The identity gives the new path at once, and after the project is opened again. Another file at the old path is another asset. No scene is written.
2. **Models.** A `.gltf` model that moves to another folder takes along the buffers and pictures that lie under its folder and that no other model of the content names. They keep their places beside it. The links in a model are changed where a file or the model moved, and no other byte of it. A link inside a `.glb` is not changed: a move that needs that is refused.
3. **What names it by path.** Before anything is written, the editor lists what names the asset, or a picture that comes along, by its path, in any spelling in a scene: entities of the saved scenes and of the open ones with unsaved changes, other fields of a scene with that text, and lines of descriptions of assets, settings and code. A scene or a model that cannot be read is listed apart. When the list is empty, the move goes on. Otherwise the dialog says the new name or the folder, how many files there are, in one row for each file where it names the asset, or which file that comes along, what comes along and which models change, and the person chooses to go on or to cancel. The move does not repair these names.
4. **Open scenes.** A scene that moves keeps its tab, its unsaved changes and its undo history. A move saves no change. The scene saves at its new path. Its recovery copy gets the new name with it.
5. **What the editor keeps by path** follows the scene or the asset: the open tabs and which is active, the kept mode and views (REQ-EDITOR-148, REQ-EDITOR-282), the recent files and the selection. What was kept for another scene at the new path goes. In the project file, `startup.default_scene` and `startup.editor_startup_map` get the new path when they name the scene. The rest of that file stays, comments too.
6. **What is refused.** A folder, a link to a file, a file that is no asset, a place outside of the content folders or in a hidden folder, a `.vmeta` that cannot be read, a name that breaks the rules below, and a name that is taken, also that of a `.vmeta`, of a recovery copy or of a file that comes along. A start scene stays in the first content folder. A move to the same place does nothing.
7. **When it is refused.** While a game plays or its program runs, a save, an import or a build runs, or a project opens. The build in the background is no reason. The checks are made again at the move. When something else names the asset by its path by then, the move is refused and the person looks again.
8. A refusal gives the reason and writes nothing.
9. **When a write fails**, the changes before it are taken back, the last one first. The message names the file and the reason. A file that cannot go back is named with the place where it is now. When an asset and its `.vmeta` are apart then, no new `.vmeta` is made, and the message says where the old one is and that the two have to be put together before the next move, import or start of the editor, which would give the asset a new identity. There is no recovery after a crash in the middle of a move.
10. **The controls.** The menu of a file in the Assets pane has Rename, which F2 opens too. Dragging an asset onto a folder moves it: in the grid or the list, in the tree, or in the path over the grid. The pane stays at its folder. A name that cannot be is said in the dialog while it is typed, and Rename cannot be used then. A move or a rename that is refused is a toast, which says which of the two it was.

## Names

A new name is refused when it is empty, begins with a dot or a space, ends with a dot or a space, has a control character or one of `< > : " / \ | ? *`, ends in `.vmeta`, or has another extension than the file. So are the names of devices, `CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9` and `LPT1` to `LPT9`, also with a raised `¹`, `²` or `³`, with any extension and in capital or small letters. These are the names that [Windows keeps](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file). `COM0` and `LPT0` are none of them.

A file whose present name breaks these rules can move to another folder with that name, and can be renamed to one that keeps them.

A name is taken when a file in the folder has the same one in small letters, or when the disk finds a file under it. The file itself does not count, so capital and small letters alone can change. A rename never replaces a file, also not one that another program made after the check; a disk without hard links has that check only. Two spellings of one accented letter count as two names, unless the disk takes them for one.

## Verification

Tests named `req_editor_276_*`, in sessions without a window on projects of their own:

| Criterion | How |
|---|---|
| 1, 3, 6 to 9 | `crates/vibe-editor/src/session/move_asset/tests.rs`: the identity, the registry and the scene after a move and in a later session, with another file at the old path; the list with one place of each kind, and one that is new since; the refusals with the files compared; the game that plays; a disk that fails at the second rename, and one that fails on the way back too, with a later start before and after the repair. Not tested: a start scene that would leave the first content folder (6), and a move during a save, an import, a build or the opening of a project (7) |
| 2 | `…/move_asset/tests/models.rs`: two models that share a buffer and a picture, with an escaped link, a link out of the folder and data in a link; the data that each model names is read after the move of a model and of a shared picture; what comes along and who names it (3); a write that fails (9) |
| 4, 5 | `…/move_asset/tests/scenes.rs`: an open scene with an unsaved change, a recovery copy and undo, saved and opened again; views of an open and of a closed scene, with others kept at the new path; a project file with a comment |
| 5 | `crates/vibe-assets/src/project/startup_text.rs`: only the two values change |
| Names | `…/move_asset/names.rs`; `…/move_asset/tests/capitals.rs`: a change of capital letters with undo and with an open start scene, another file in other letters, and a name that was taken after the check |
| 10 | `crates/vibe-editor/tests/assets/moving.rs`: the menu, F2, a drop on each kind of folder, the list with both answers, a file that cannot be read, and a refused drop. `crates/vibe-editor/src/shell/dialogs/move_asset/users.rs`: the words of the rows |

## Notes

- Undo of a move is REQ-EDITOR-304.
- A path in an undo step, on the clipboard or in the history of a scene that names no identity stays a path. It finds nothing after the move, as in a scene that was not converted (REQ-EDITOR-299, criterion 6).
- A folder that is empty after its files moved with a model stays.
- The files are searched twice, before the dialog and after the answer: the second search makes sure that nothing changed meanwhile. Each search reads a file once.
- What stays open is listed in #1526.
- New folder is REQ-EDITOR-300, Duplicate REQ-EDITOR-301, Delete REQ-EDITOR-302.
