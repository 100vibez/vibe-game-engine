# REQ-EDITOR-028: Focus brings the selected entities into view

| Field | Value |
|---|---|
| ID | REQ-EDITOR-028 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #72; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Viewport pane SHALL offer a Focus action that points the camera at the selected entities and moves it to a distance from which all of them are in view, keeping the direction of view.

## Rationale

In the old interface F and the context menu's Focus move the camera's focus point to the first selected entity, or to the origin when nothing is selected, and never change the distance (issue #47). A large entity, or a second selected one, can stay out of view, and with nothing selected the camera jumps away from what the user was looking at.

## Acceptance criteria

1. With a selection, Focus makes the centre of the bounds of the selected entities the camera's focus point, shown in the middle of the viewport, and the whole of those bounds is inside the viewport. The bounds of an entity are those of its mesh, or of a cube one unit wide when it draws none.
2. Focus does not change the direction from which the camera looks.
3. With nothing selected, Focus is disabled and the camera does not move.

## Verification

`req_editor_028_focus_brings_the_selection_into_view` in `crates/vibe-editor/tests/viewport_tools/` clicks Focus and projects the corners of two cubes; `req_editor_071_a_model_is_hit_where_its_file_has_triangles` checks Focus on a model; `req_editor_028_*` in `crates/vibe-editor/tests/session/viewport.rs` checks the operation of the session.

## Notes

Focus is a button of the controls over the viewport (REQ-EDITOR-140). The bounds are at the world transforms of the entities (REQ-EDITOR-069). The distance leaves a margin around a sphere that encloses them, and stays between 0.5 and 500 units like the zoom. The key F is REQ-EDITOR-043.
