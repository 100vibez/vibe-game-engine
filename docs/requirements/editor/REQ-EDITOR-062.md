# REQ-EDITOR-062: A gizmo drag changes every selected entity

| Field | Value |
|---|---|
| ID | REQ-EDITOR-062 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #179; issue #125 |
| Crates | `vibe-editor` |

## Requirement

A gizmo drag SHALL give every selected entity that has no selected ancestor the same change as the entity the gizmo is on: the same distance with Move, the same turn around the entity's own position with Rotate, and the same factor of scale with Scale. The drag SHALL be one undo step for all of them.

## Rationale

With several entities selected, a drag changed only the first one (issue #125), so a group was placed one entity at a time. A transform is relative to the parent, and a game applies the parent's transform to its children. A selected child of a selected parent therefore follows the parent already: a change of its own would move it twice.

## Acceptance criteria

1. Move: every selected entity moves by the same distance along the handle's axis; rotation and scale do not change. During a surface drag only the lead turns and the roots share its world displacement (REQ-EDITOR-279).
2. Rotate: every selected entity turns by the same angle around the handle's axis, each around its own position; no position changes.
3. Scale: the scale of every selected entity is multiplied by the same factor on the handle's axis; no position changes.
4. An entity that is not selected does not change.
5. A selected entity with a selected ancestor, at any depth, does not change, and the gizmo is not placed on it: the gizmo is at the first selected entity that has no selected ancestor.
6. One Undo after the drag puts back the transforms of all entities, and one Redo the changed ones.
7. Escape during the drag gives every entity the transform it had when the drag began, and records no undo step.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/group.rs`, named `req_editor_062_*`. The command of the undo step has unit tests in `crates/vibe-editor/src/commands/transform_drag.rs`.

## Notes

The entities of a drag are `EditorSession::gizmo_entities`. `drag_transform` takes the new transform of the entity with the gizmo and gives the others the same change; a part of the transform that this entity did not change is kept exactly in the others. The undo step is named `Transform 'name'` for one entity and `Transform N entities` for several. The limits of REQ-EDITOR-026 hold: the scale factor of one drag is between 0.1 and 10, and the handles follow the world axes unless Local is on (REQ-EDITOR-063).

The change is the same in the world (REQ-EDITOR-069): the distance and the turn of the entity with the gizmo are taken into the world through the world transform of its parent, and into the space of each other entity through the world transform of that entity's parent. `req_editor_062_a_follower_under_a_turned_parent_*` in `crates/vibe-editor/tests/viewport_tools/group.rs` check it. Turning a group around one common point is not part of this requirement.
