# REQ-EDITOR-033: Scenes are opened and saved with file dialogs from the File menu

| Field | Value |
|---|---|
| ID | REQ-EDITOR-033 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #74; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The File menu SHALL open a scene file chosen in a file dialog, save the active scene to its file, and save it to a file chosen in a file dialog, reporting a failure in the Console.

## Rationale

Without these the egui editor cannot keep any work. The old interface has the same three actions; they are ported with the file dialogs because they share them with the question of REQ-EDITOR-034.

## Acceptance criteria

1. Open Scene... asks for a scene file and opens it as a new active scene, or makes it the active scene if it is open already. The other open scenes stay open. Cancelling the file dialog changes nothing.
2. Save Scene writes the active scene to its file. A scene with no file gets the Save As file dialog.
3. Save Scene As... asks for a file and writes the active scene to it; the file becomes the scene's file. Cancelling the file dialog changes nothing.
4. The file dialogs start in the folder of the scene's file, else in the project's `Scenes` folder, else in its content folder; Save As suggests `<scene name>.vscene`.
5. A failed save leaves the scene marked as changed and puts an error in the Console.
6. Save Scene and Save Scene As... are disabled, not hidden, while no scene is open.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/save_dialogs.rs`, named `req_editor_033_*`. That cancelling the file dialog of Open Scene... changes nothing (criterion 1) is checked by `req_editor_033_cancelling_open_scene_changes_nothing`, and that the file dialogs start in the content folder when the project has no `Scenes` folder (criterion 4) by `req_editor_033_without_a_scenes_folder_the_dialogs_start_in_the_content_folder`. The native file dialog is replaced by a picker that answers with prepared paths and records the requests.

## Notes

The shortcuts are REQ-EDITOR-041, and Open Recent Scene and Save Project are REQ-EDITOR-040. The open scenes are shown as tabs (REQ-EDITOR-036): a scene that New Scene or Open Scene... moved away from stays open in its tab, and is asked about by REQ-EDITOR-034.
