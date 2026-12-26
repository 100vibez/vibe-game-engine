# REQ-EDITOR-300: A new folder can be made in the Assets pane

| Field | Value |
|---|---|
| ID | REQ-EDITOR-300 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1377 |
| Crates | `vibe-editor` |

## Requirement

The Assets pane SHALL make a new, empty folder with the name that the person gives, in the folder that they point at or that is shown, and SHALL change nothing when the folder cannot be made.

## Rationale

Assets can be moved onto folders (REQ-EDITOR-276), but a new folder needs the file manager and a Refresh.

## Acceptance criteria

1. The menu of a folder, in the grid, the list and the tree, and that of the empty space have New Folder. It makes the folder in that folder, or in the folder shown.
2. The dialog names the folder in which the new one will be made, and proposes a name that is free there, also right after another new folder. It gives the reason for a name that cannot be, and Create cannot be used then.
3. One empty folder is made. No other file or folder is made or changed.
4. A name follows the rules of REQ-EDITOR-276, "Names". A name that a file or a folder there has is refused, also when only capital and small letters differ, and also when it was taken after the question.
5. A parent that is missing, hidden or outside of the content folders is refused.
6. A refusal, also one of the system, gives the reason in the dialog and leaves the files as they were. Cancel does too.
7. The new folder is then selected in the tree and shown in the grid.

## Verification

Tests named `req_editor_300_*`:

| Criterion | How |
|---|---|
| 3 to 6 | `crates/vibe-editor/src/session/new_folder/tests.rs`: all files and folders of the project compared before and after, for folders that are made and for each refusal; a name that is taken after the check; a folder in which the system lets nobody write (macOS and Linux) |
| 1, 2, 4, 6, 7 | `crates/vibe-editor/tests/assets/new_folder.rs`: the menu of the empty space, a tile, a row of the list and one of the tree; two folders one after the other; a wrong name, Enter, Escape and Cancel; a name that is taken while the dialog is open, and a parent that is gone; the new folder after a search; a picture of the menu and one of the dialog |

## Notes

- There is no key. The usual one, Ctrl + Shift + N (Cmd + Shift + N on macOS), is New Project.
- It works while a game plays and during a save or a build: no file that these read changes.
- Git keeps no empty folder.
- Rename, move and deletion of folders are not in it. Undo is REQ-EDITOR-304.
