# REQ-EDITOR-003: The viewport pane shows the active scene

| Field | Value |
|---|---|
| ID | REQ-EDITOR-003 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | `docs/decisions/ADR-0002-editor-ui-toolkit.md`; issue #67 |
| Crates | `vibe-editor` |

## Requirement

The viewport pane SHALL show the grid and the entities of the active scene as seen from the editor's camera, at the size of the pane.

## Rationale

The viewport is how the user sees what the other panels change. In the egui editor the scene is drawn into a texture that the pane shows, so that the same code draws it in the window and in a test with no window.

## Acceptance criteria

1. With no scene open, the pane shows the grid and the text "No scene is open".
2. An entity of the active scene changes the picture; undoing its creation gives back the picture of the empty scene.
3. Moving the camera changes the picture.
4. The picture has the size of the pane in physical pixels and follows it when the pane is resized; a pane with no area keeps the last size.

## Verification

Tests in `crates/vibe-editor/tests/viewport.rs`, named `req_editor_003_*`: they render on a GPU or a software driver with no window, read the picture back and compare pixels. The text of criterion 1 is checked by `req_editor_002_file_menu_opens_a_scene_and_requests_exit` in `tests/shell.rs`. That the size of the pane is turned into physical pixels (criterion 4) is checked by `req_editor_003_the_pane_asks_for_its_size_in_physical_pixels`, at two pixels per point.

That a pane with no area keeps the last size is checked by `req_editor_003_a_pane_with_no_area_keeps_the_last_size`, through the shell with a window of no size, as when it is minimized (#493).

## Notes

The scene is drawn by the editor's own small renderer, as in the old interface: every entity is a cube. Drawing it with the engine renderer is a separate piece of work.
