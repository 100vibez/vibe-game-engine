# REQ-EDITOR-070: The viewport draws every entity of the scene, or says what it leaves out

| Field | Value |
|---|---|
| ID | REQ-EDITOR-070 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #125 |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL draw every enabled entity of the active scene that a game draws, whatever their number, and SHALL tell the user when it leaves any of them out.

## Rationale

The editor's own renderer had room for 256 entities. Every enabled entity after them was left out with no message, and could still be clicked, because the hit test did not apply the limit.

## Acceptance criteria

1. A scene of 2000 enabled cubes, each in its own place, is drawn whole: the picture has each of them, the last one in the document included, and it matches that of `HeadlessRenderer` as in REQ-EDITOR-068, criterion 1.
2. Disabled entities do not reduce the number of enabled entities that are drawn: in a scene whose first 300 entities are disabled, the 301st is drawn.
3. When the viewport cannot draw some entities, for example because the GPU has no memory for them, it draws the others, puts one warning in the Console that gives how many were left out, and shows the number in the viewport until they are drawn again. The warning is not repeated in every frame.
4. Every entity that the hit test can select is drawn, and every drawn entity can be selected (REQ-EDITOR-024).

## Verification

GPU tests with no window in `crates/vibe-editor/tests/viewport_renderer/placement.rs` and tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/overlays.rs`, named `req_editor_070_*`.

| Criterion | Test |
|---|---|
| 1 | `req_editor_070_two_thousand_cubes_are_drawn` compares the picture with that of `HeadlessRenderer`, and with the one without the last cube |
| 2 | `req_editor_070_disabled_entities_take_no_room_from_the_enabled_ones` |
| 3 | `req_editor_070_one_warning_says_how_many_entities_are_left_out` (the picture and the messages) and `req_editor_070_what_is_left_out_is_said_in_the_viewport_and_cannot_be_hit` (the text in the viewport and in the Console). They limit the room with `ViewportTarget::set_room`, which exists for tests |
| 4 | Inspection of `EditorSession::visible_entities` in `crates/vibe-editor/src/session/picture.rs`: the hit test and the markers take their entities from it, and it has no entity that the picture left out. The second test of criterion 3 clicks on entities that are left out, and on one of them when it is drawn again |

## Notes

The scene is drawn by the engine's renderer, whose table of objects grows with the scene up to what the GPU can bind (REQ-RND-037). An entity is also left out when its model has no mesh that can be drawn. How fast a large scene is drawn is a question of the renderer (`devlog/roadmap/render-engine.md`).

The contents of an instance of another scene are drawn but are not entities of the document. A click selects the entity of the instance, by its marker.

The work is tracked in issue #321.

Accepted by the maintainer on 2026-12-12 (#471).
