# REQ-EDITOR-034: The editor asks before it closes scenes with unsaved changes

| Field | Value |
|---|---|
| ID | REQ-EDITOR-034 |
| Area | Editor |
| Priority | Critical |
| Status | Verified |
| Source | Issue #45; issue #74; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

Before the editor exits, or opens or creates a project in place of the open scenes, it SHALL ask about each open scene with unsaved changes, by name, whether to save it, and SHALL go on only once each such scene is saved or the user has chosen not to save it.

## Rationale

The old interface loses work here (issue #45). On exit its dialog names the first unsaved scene but Save saves the active one; Don't Save shows the dialog again for as long as any scene is unsaved, so the editor never exits that way; and a Save As that is cancelled or fails still goes on with the action. Opening another project asks nothing. A new scene that nothing has changed counts as unsaved, so the question also comes when nothing can be lost.

## Acceptance criteria

1. File > Exit, the window's close button, opening a project (REQ-EDITOR-031) and creating one (REQ-EDITOR-032) ask the question when a scene would lose changes, and otherwise act at once.
2. The scenes asked about are those with unsaved changes, in the order they were opened, except an untitled scene with no entity, description or metadata, and an untitled scene that is still as File > New Scene made it (REQ-EDITOR-097).
3. The question names one scene, says how many others have unsaved changes, and offers Save, Don't Save and Cancel.
4. Save saves the scene named, whether it is the active scene or not; a scene with no file gets the Save As file dialog. Then the next scene is asked about, and after the last one the action is carried out.
5. When that Save As is cancelled, the question stays. When the save fails, the question stays and shows the reason, which is also in the Console. The action is not carried out.
6. Don't Save goes on to the next scene without saving; its changes are dropped only if the action is carried out.
7. Cancel and Escape give up the action. A dialog that led to it, the project browser or New Project, shows again as it was.
8. The picture of the question matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/save_dialogs.rs`, and `req_editor_034_unsaved_scenes_leave_out_blank_untitled_scenes` and `req_editor_034_a_scene_is_saved_by_its_tab_whether_active_or_not` in `crates/vibe-editor/tests/session/projects.rs`, all named `req_editor_034_*`. The window's close button calls `EditorShell::request_exit`, which the tests call directly; the window closes once `EditorShell::exit_requested` is true. The snapshot is `tests/snapshots/unsaved_changes.png`. That an untitled scene with no entity but with a description or metadata is asked about (criterion 2) is checked by `req_editor_034_an_untitled_scene_with_a_description_or_metadata_is_asked_about`.

## Notes

New Scene and Open Scene... close no scene, so they ask nothing; the old interface asks on New Scene although the scene stays open. Closing one scene asks the same question about that scene (REQ-EDITOR-039). The Stop of play mode and autosave, the other items of issue #45, are REQ-EDITOR-045 and REQ-EDITOR-046.
