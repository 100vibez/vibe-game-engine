# REQ-EDITOR-273: While the editor has the input during Play, its gizmo, the outline of the selection and picking work on the game's picture in the Viewport

| Field | Value |
|---|---|
| ID | REQ-EDITOR-273 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #951, found by #920; ADR-0130 |
| Crates | `vibe-editor`, `vibe-engine` |

## Requirement

While a game plays in the Viewport and the editor has the input, the Viewport SHALL show the tools of the gizmo, the outline of the selection and the gizmo where the game draws the selected entity, seen through the camera that drew the frame shown; a drag of a handle SHALL move the entity from where the game draws it and send the change to the game, and a click SHALL select the entity that the game draws under the pointer.

## Rationale

Edits of the scene reach the game in the Viewport (ADR-0115), but the editor drew nothing of its own over the game's picture, so an entity could be moved during Play only with the Inspector's fields. Shipped editors let the user select and move what the running game shows. The game's bodies are not where the scene has them: the gizmo has to be where the user sees the entity, and the drag has to start there (ADR-0130).

## Acceptance criteria

1. The editor tells the game which entities it watches, the selection, when the selection changes; the game says with each frame the view of its camera and where it draws them (REQ-CORE-027), and the editor takes what was said of the frame that it shows.
2. While the editor has the input, the Viewport shows the tools Select, Move, Rotate and Scale with the space, snapping and surface alignment without the view choices. The editor's camera also allows Focus and navigation (REQ-EDITOR-295). Q, W, E and R choose the tool only over the picture and never while flying. Hovering the strip enables no tool shortcut. While the game has the input, none of it is shown and a drag in progress ends.
3. The gizmo of the active tool is on the first entity of the drag where the game draws it, its axes those of the world or of the entity as the game turns it; nothing is drawn while the game says no place for it, or no camera.
4. A drag of a handle starts from the game's place, gives the entity the transform that puts the grabbed point under the pointer, sends it to the game at each frame of the editor while the button is down, also when the pointer holds still, and is one undo step of the scene. Releasing over the strip ends the drag without activating the input button. Shift leaves axis drags unchanged in Play. Model drops use the displayed camera and request places separately from clicks (REQ-EDITOR-279).
5. A click in the picture asks the game where its entities are, and selects the nearest entity whose mesh the ray of the displayed view meets at the game's place: alone, or added to the selection or taken out of it with Ctrl (Cmd on macOS); a click that hits nothing clears the selection, unless with Ctrl. The Hierarchy shows the selection.
6. The outline of the selection, in the selection's orange, goes around the meshes of each selected entity and of what is under it, where the game draws them.
7. The input pill (REQ-EDITOR-253) sits above the tools in its own strip when visible. Use the picture bounds and displayed frame in [REQ-EDITOR-278](REQ-EDITOR-278.md) criterion 6 for picking, the outline and gizmo, including while a resize is pending.

## Verification

For the strip, see the layout and tools checks in [REQ-EDITOR-278](REQ-EDITOR-278.md#verification).

`req_editor_273_*` in `crates/vibe-editor/tests/play_game/game_tools.rs`, with a game of the test that draws every entity 2 m from its place in the scene: the camera and the place of the selection that the game says (1, 3); a drag through the session that starts at the game's place and sends the position (4); picking at the game's place and not at the scene's, with Ctrl, and a click on nothing (5); and the shell with the release keys, the tools, a click that selects and a drag of the arrow of X that moves the entity along X from the game's place and reaches the game (2, 3, 4, 5). `req_editor_273_the_own_transform_is_the_place_under_the_parent` in `crates/vibe-editor/src/session/game_sight.rs` (3) and `req_editor_273_the_outline_goes_around_the_points_and_leaves_the_inner_ones_out` in `crates/vibe-editor/src/shell/viewport/game_tools.rs` (6). Criteria 6 and 7 and the look are judged on screenshots of the editor playing the demo, with the Box on the ledge selected, picked, lifted and let fall.

## Notes

Sprites, tiles and text are not picked in the game's picture yet, and the outline is the convex hull of the meshes, drawn over what hides them (ADR-0130, "Consequences"). See REQ-EDITOR-295 for switching cameras.
