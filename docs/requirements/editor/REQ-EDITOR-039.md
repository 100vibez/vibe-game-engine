# REQ-EDITOR-039: A scene is closed from its tab, the File menu or the keyboard

| Field | Value |
|---|---|
| ID | REQ-EDITOR-039 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #45; issue #73; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL close an open scene from the close button of its tab, and the active scene with File > Close Scene and Ctrl+W, and SHALL first ask whether to save the scene when closing it would lose changes.

## Rationale

A scene that cannot be closed stays open until the editor exits. The question is the one of REQ-EDITOR-034, about the one scene that is closed; the other scenes stay open, so they are not asked about.

## Acceptance criteria

1. A scene with nothing to lose closes at once. The Console says which scene was closed.
2. When the active scene is closed, the scene that takes its place in the order becomes active, or the last scene when there is none after it. When the last scene is closed, no scene is open.
3. A scene that would lose changes shows the question of REQ-EDITOR-034 for that scene only, whatever the state of the other scenes.
4. Save saves the scene, with the Save As file dialog when it has no file, and then closes it. When that dialog is cancelled or the save fails, the scene stays open and the question stays.
5. Don't Save closes the scene without saving it. Cancel and Escape leave it open.
6. File > Close Scene and Ctrl+W close the active scene by the same rules, and are disabled while no scene is open.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/scene_tabs.rs`, named `req_editor_039_*`.

`req_editor_039_a_failed_save_keeps_the_scene_and_the_question` and `req_editor_039_escape_leaves_the_scene_open` check criteria 4 and 5.

## Notes

On macOS the shortcut is Cmd+W. The old interface has no shortcut and no menu item for this. The close button of a tab, and closing a tab with the middle button, are REQ-EDITOR-161.
