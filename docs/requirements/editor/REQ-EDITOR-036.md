# REQ-EDITOR-036: The open scenes are shown as tabs

| Field | Value |
|---|---|
| ID | REQ-EDITOR-036 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #73; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL show one tab for each open scene, in the order the scenes were opened, SHALL show which scene is active and which would lose changes if closed, and SHALL make a scene the active one when its tab is clicked.

## Rationale

Several scenes can be open, and every pane shows the active one. Without the tabs the user cannot see which scenes are open or go back to one. The mark uses the same rule as the question about unsaved changes (REQ-EDITOR-034), so a mark means that closing the scene asks a question; the old interface marks a new scene that holds nothing.

## Acceptance criteria

1. The tabs are between the menu bar and the panes, one per open scene, in the order the scenes were opened.
2. The tab of the active scene is shown selected.
3. A click on a tab makes its scene the active one, and the panes show that scene.
4. The name on a tab is followed by a mark while closing the scene would lose changes: the scene has unsaved changes and is not an untitled scene with no entity, description or metadata, nor one still as File > New Scene made it.
5. In play mode the tabs are disabled, and so are New Scene, Open Scene, Open Recent Scene and Close Scene: `EditorSession::activate_scene` and `EditorSession::close_scene` refuse.
6. The picture of the tabs matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/scene_tabs.rs`, named `req_editor_036_*`. The snapshot is `tests/snapshots/scene_tabs.png`.

`req_editor_036_open_recent_scene_is_disabled_in_play_mode` checks Open Recent Scene in play mode.

## Notes

Play mode keeps a copy of the scene it started in and puts it back into the active scene at Stop, so the active scene must not change meanwhile. The other ways to change the scene in play mode are refused by REQ-EDITOR-044. Closing a scene is REQ-EDITOR-039. How the tabs look is REQ-EDITOR-160; the mark of criterion 4 is a dot in the place of the close button (REQ-EDITOR-161), and long names are cut (REQ-EDITOR-162).
