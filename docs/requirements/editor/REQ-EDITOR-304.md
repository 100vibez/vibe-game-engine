# REQ-EDITOR-304: What was done to files in the Assets pane can be undone

| Field | Value |
|---|---|
| ID | REQ-EDITOR-304 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1380; [ADR-0210](../../decisions/ADR-0210-undo-of-file-operations.md) |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL undo and redo a rename, a move, a new folder, a copy and a deletion that were made in the Assets pane, and SHALL refuse a step when it would write over a file or when the files are not those that the step left.

## Rationale

A person who tidies a project makes mistakes as in a scene, and expects the same key to take them back. Files change outside of the editor too, so a step that was safe a minute ago need not be safe now.

## Acceptance criteria

1. After Undo of a step every file of the project has the path and the bytes of before, and no folder of the step is left. After Redo they are as the step left them. This holds for steps one after the other, back and forth. An asset without a `.vmeta` gets one when the project is read again, as after any change.
2. The identity of an asset is the same after Undo and Redo, also that of a copy, so what names it by identity finds it. A model goes back with exactly the files that came along, and its links have their old text, unless the model was changed since. A scene that is open, the start scene of the project and what the editor keeps by path follow, as after a move (REQ-EDITOR-276).
3. A step is refused with the reason, and no file is changed, when:
   - something is at a place that a file goes back to, also in other capital and small letters;
   - a file of the step is gone, is another asset now, or is not in the trash any more;
   - a folder to remove is not empty;
   - something names the asset by its path, or uses the copy, and would not find it after the step, but for what the person agreed to before Redo of a move;
   - what uses the asset has changed before Redo of a deletion;
   - moves are refused, as while a game plays (REQ-EDITOR-276, criterion 7). A new folder has no such reason.

   The step stays, so that it can go after the reason is gone. A step whose file or folder is gone for good is dropped.
4. When a write fails, the files are as before the step. If they cannot all go back, the Console says where each one is, and all steps of files are dropped.
5. The last 50 steps are kept while the project is open, apart from the steps of the scenes. Something new that is done drops what was undone.
6. Undo and Redo, by key and by menu, act on files after a press in the Assets pane, or after Duplicate or Delete of an asset. They act on the active scene after a press in another pane, after something is dropped there, or after a command that changes the scene. A press in a menu or a dialog changes nothing of that. When the one has no step, the other is not touched.
7. The Edit menu says which step each acts on, such as "Undo Rename brick.png". An item that has none is disabled and says only "Undo" or "Redo".

## Verification

Tests named `req_editor_304_*`:

| Criterion | How |
|---|---|
| 1 to 5 | `crates/vibe-editor/src/session/move_asset/tests/undo.rs`, with a folder as the trash: every file of the project compared before and after, twice back and forth, for each kind of step; two models that share files; an open scene with changes that the project starts with; each refusal; a disk that fails, and one that fails on the way back too. Not tested: the limit of 50 (5) |
| 6, 7 | `crates/vibe-editor/tests/assets/undo.rs`: the keys and the items after a press in the Assets pane and in the Hierarchy, after a command of the menu, and after a scene is dropped on the Viewport |

## Notes

- The steps of the scenes and of the files have no common order. ADR-0210 says why.
- On macOS the file manager can put a hidden file into a folder that it showed. Such a folder is not empty.
- An import is no step. Delete takes an imported file back.
- Materials that entities share (REQ-EDITOR-290, #671) are to use the same history for their saves. That is not built.
