# REQ-EDITOR-069: The viewport places each entity by its world transform

| Field | Value |
|---|---|
| ID | REQ-EDITOR-069 |
| Area | Editor |
| Priority | High |
| Status | Proposed |
| Source | Issue #125 |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL draw, hit-test, focus and put the gizmo on each entity at its world transform, which is its own transform combined with those of its ancestors, as a game places it.

## Rationale

The transform of an entity in a scene is relative to its parent (`EntityData::transform`, `crates/vibe-scene/src/entity.rs`), and a game combines it with the transforms of the ancestors. The viewport uses the entity's own transform alone: `EntityRenderer::prepare` for the drawing, `entity_at` in `crates/vibe-editor/src/shell/viewport/pick.rs` for the click, `focus_on_selection` in `crates/vibe-editor/src/session/viewport.rs` for Focus, and the gizmo for its position and its local axes (REQ-EDITOR-063, Notes). A child of a moved, rotated or scaled parent is therefore shown, clicked and dragged in another place than the game shows it.

## Acceptance criteria

1. A child at position (1, 0, 0) of a parent at position (5, 0, 0), rotated 90° about Y and scaled 2, is drawn where a game draws it: the viewport's picture of the scene matches that of `HeadlessRenderer` as in REQ-EDITOR-068, criterion 1.
2. A click on the drawn child selects the child; a click at the place that its own transform alone gives, where nothing is drawn, selects nothing (REQ-EDITOR-024).
3. The handles of the gizmo are at the world position of the entity. With the axes of the entity (REQ-EDITOR-063), they point along its world axes, turned by its own rotation and those of its ancestors.
4. Dragging the X arrow of the Move tool on that child, with the world axes, moves the child along the world X axis by the distance the pointer moved along it; the change is stored in the child's own transform, relative to its parent, and the parent does not change.
5. Rotate and Scale on a child act about the child's world position and along the chosen world or entity axes; the parent does not change.
6. Focus brings the world bounds of the selected entities into view (REQ-EDITOR-028).
7. Moving, rotating or scaling a parent, by the gizmo or the Inspector, moves its descendants in the picture of the next frame, and their own transforms do not change.
8. An entity whose parent is not in the scene is placed as if it had no parent.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/hierarchy.rs`, named `req_editor_069_*`, for criteria 2 to 6: they project points with the session's camera and the world transform of the entity, click or drag there, and check the selection and the stored transforms. Criteria 1 and 7 are GPU tests in `crates/vibe-editor/tests/viewport_renderer.rs` that compare pictures. Criterion 8 is a unit test of the function that computes the world transform from a `SceneDocument`, beside it.

## Notes

The world transform is computed from the `SceneDocument` that the editor edits, so the hit test and the gizmo need no GPU device and stay testable with `egui_kittest`. A game computes it with `compute_global_transforms` in `vibe-core`; both must give the same result, which criterion 1 checks.

The drawing in criteria 1 and 7 depends on REQ-EDITOR-068. Criteria 2 to 6 do not: they can be implemented with the current cubes first, by applying the world transform in `entity_at`, the gizmo and Focus. When REQ-EDITOR-068 is implemented, the hit test follows the world bounds of the drawn mesh (REQ-EDITOR-071, criterion 6).

This changes what REQ-EDITOR-024 (Notes), REQ-EDITOR-026 and REQ-EDITOR-063 (Notes) say about the transform of the parent; the implementing pull request updates them.

The work is tracked in issue #321.
