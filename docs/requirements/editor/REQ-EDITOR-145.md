# REQ-EDITOR-145: The view mode of the viewport chooses whether the picture is the lit scene or a buffer of the renderer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-145 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Viewport" |
| Crates | `vibe-editor` |

## Requirement

The view mode menu of the viewport SHALL offer the lit scene and the views of the renderer's work that the engine has (the depth, the shadow cascades of the sun and the overdraw), and the viewport SHALL draw the chosen one with the project's render settings otherwise unchanged.

## Rationale

When a scene looks wrong, the first question is which part of the renderer is wrong: is it depth, shadows, or too many layers drawn over each other? The renderer has views of these parts (`DebugVisualization`), but the editor could not show them.

## Acceptance criteria

1. The view mode pill shows the name of the mode: Lit, Depth, Shadow Cascades or Overdraw. Lit is the mode when the editor starts.
2. Choosing a mode other than Lit draws the picture with that view of the renderer, and the render settings of the project are otherwise the same; choosing Lit draws the scene as before.
3. A mode that the project's settings cannot draw (Shadow Cascades without shadows of the sun) is disabled in the menu, with a tooltip that says why.
4. The mode is a choice of the editor: it changes nothing in the scene, in the project's settings or in what a game draws.

## Verification

Unit tests `req_editor_145_*` in `crates/vibe-editor/src/session/view_mode.rs` check the configuration of each mode and that Shadow Cascades needs shadows of the sun. `req_editor_145_the_view_mode_is_chosen_in_its_menu` in `crates/vibe-editor/tests/viewport_tools/controls.rs` chooses the modes in the menu; the GPU test `req_editor_145_a_view_mode_draws_its_view_and_lit_draws_the_scene_again` in `crates/vibe-editor/tests/viewport_renderer/view.rs` checks that a view is another picture and that Lit gives the scene again.

## Notes

The design names Unlit and Wireframe too. The renderer has no such views yet; they belong to the renderer and are issue #705.
