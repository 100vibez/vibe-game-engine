# REQ-EDITOR-298: The view mode of the viewport also offers Unlit and Wireframe

| Field | Value |
|---|---|
| ID | REQ-EDITOR-298 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #705, found in #668; `docs/editor/design.md`, "Viewport"; REQ-EDITOR-145, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/705#issuecomment-7897071976) |
| Crates | `vibe-editor` |

## Requirement

The view mode menu of the viewport SHALL also offer Unlit and Wireframe, drawn by the views of the renderer (REQ-RND-082, REQ-RND-083), with the project's render settings otherwise unchanged.

## Rationale

The design of the editor names Unlit and Wireframe in the view mode. REQ-EDITOR-145 left them out, as the renderer did not have them.

## Acceptance criteria

1. **The menu.** The menu offers, in this order: Lit, Unlit, Wireframe, Depth, Shadow Cascades and Overdraw. The pill shows the name of the mode. Each mode has a tooltip that says what it shows:
   - Unlit: the colour of each material, without light;
   - Wireframe: the edges of the triangles.
2. **Drawing.** Choosing Unlit or Wireframe draws the picture of the viewport with that view, and the project's render settings are otherwise the same. Choosing Lit draws the scene as before. No setting of the project disables them.
3. **Over them.** The grid and the outline of the selection, which the picture of the Viewport draws, and the handles of the tools and the markers of entities, which the pane draws, are over Unlit and Wireframe as over the other modes, with the choices of the Gizmos menu (REQ-EDITOR-158). How much of a marker the scene hides is measured from the depth of the scene (REQ-EDITOR-157), the same as in Lit.
4. **The 2D mode.** Both work in the 2D mode of the viewport (REQ-EDITOR-148).
5. **A choice of the editor.** Unlit and Wireframe change nothing in the scene, in the project's settings or in what a game draws, as REQ-EDITOR-145, criterion 4, says. The frames of a game that plays in the Viewport are shown as the game drew them, whatever mode is chosen.
6. **Room.** With Wireframe chosen, the right group of the controls stays in one row, as REQ-EDITOR-158, criterion 8, says.

## Verification

| Criterion | How |
|---|---|
| 1 | Unit tests `req_editor_298_*` in `crates/vibe-editor/src/session/view_mode.rs`: the order, names and tooltips; the menu in `crates/vibe-editor/tests/viewport_tools/controls.rs` |
| 2 | Each mode's configuration in `view_mode.rs`, with and without shadows of the sun and with the surface "none"; a GPU test in `crates/vibe-editor/tests/viewport_renderer.rs` that each mode draws its view and Lit draws the scene again |
| 3 | In `viewport_renderer.rs`: the grid and the outline of the selection in the picture of the Viewport with Unlit and Wireframe. Apart from the picture, in the pane: a handle and a marker over it, and a marker behind a wall dimmed by the same share as in Lit |
| 4 | Both modes in the 2D mode in `viewport_renderer.rs` |
| 5 | The scene, the project's settings and a game's configuration are unchanged after each mode. A frame supplied as a game's frame in the Viewport is shown with the same bytes with each mode chosen |
| 6 | The row test of REQ-EDITOR-158 with Wireframe |

## Notes

The amendments below are included with the implementation.

- REQ-EDITOR-145, the requirement and criterion 1: the modes are Lit, Unlit, Wireframe, Depth, Shadow Cascades and Overdraw.
- REQ-EDITOR-145, Notes: "The design names Unlit and Wireframe too…" is replaced by a reference to this requirement.

[ADR-0146](../../decisions/ADR-0146-material-and-triangle-views.md) records both views. The Play check reads all pixels of the frames in `req_editor_250_the_viewport_shows_the_frames_of_the_game`.

Which views are offered is set in `crates/vibe-editor/src/session/view_mode.rs`. The views themselves are the renderer's, REQ-RND-082 and REQ-RND-083.
