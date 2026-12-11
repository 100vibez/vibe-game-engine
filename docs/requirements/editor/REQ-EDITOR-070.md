# REQ-EDITOR-070: The viewport draws every entity of the scene, or says what it leaves out

| Field | Value |
|---|---|
| ID | REQ-EDITOR-070 |
| Area | Editor |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #125 |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL draw every enabled entity of the active scene that a game draws, whatever their number, and SHALL tell the user when it leaves any of them out.

## Rationale

`EntityRenderer` has room for 256 entities (`MAX_ENTITIES` in `crates/vibe-editor/src/entity_renderer.rs`). It draws the first 256 enabled entities of the document; every enabled entity after them is left out with no message. Before pull request #443 it took the first 256 entities, disabled ones included, and drew the enabled ones among them. The hit test does not apply that limit (REQ-EDITOR-024, Notes), so an entity that is not drawn can still be clicked.

## Acceptance criteria

1. A scene of 2000 enabled cubes, each in its own place, is drawn whole: the picture has each of them, the last one in the document included, and it matches that of `HeadlessRenderer` as in REQ-EDITOR-068, criterion 1.
2. Disabled entities do not reduce the number of enabled entities that are drawn: in a scene whose first 300 entities are disabled, the 301st is drawn.
3. When the viewport cannot draw some entities, for example because the GPU has no memory for them, it draws the others, puts one warning in the Console that gives how many were left out, and shows the number in the viewport until they are drawn again. The warning is not repeated in every frame.
4. Every entity that the hit test can select is drawn, and every drawn entity can be selected (REQ-EDITOR-024).

## Verification

GPU tests with no window in `crates/vibe-editor/tests/viewport_renderer.rs`, named `req_editor_070_*`: criteria 1 and 2 render the scenes and check a pixel of the last cube against the background and the picture against `HeadlessRenderer`. Criterion 3 is a test that limits the room of the viewport to fewer entities than the scene has, through a setting that exists for tests, and checks the Console and the text in the viewport with `egui_kittest`. Criterion 4 is checked by inspection: the hit test and the drawing take their entities from the same list.

## Notes

With REQ-EDITOR-068 the scene is drawn by the engine's renderer, whose table of objects grows with the scene, so criterion 1 follows from it. Criterion 2 can be met at once in `EntityRenderer::prepare` by counting only enabled entities against the limit; criterion 3 by the warning there. No timing is asked for: how fast a large scene is drawn is a question of the renderer (issue #86).

The work is tracked in issue #321.

Accepted by the maintainer on 2026-12-12 (#471).

**As built (issue #321, first step): criterion 2.** `EntityRenderer::prepare` leaves out the disabled entities before it takes the first 256, so they take no room. `req_editor_070_disabled_entities_take_no_room_from_the_enabled_ones` in `crates/vibe-editor/tests/viewport.rs` draws 300 disabled entities and then one enabled entity, and finds the enabled one in the picture; it is in that file, with the other tests of the viewport's picture, until `crates/vibe-editor/tests/viewport_renderer.rs` exists. Criteria 1, 3 and 4 are left for the next steps.
