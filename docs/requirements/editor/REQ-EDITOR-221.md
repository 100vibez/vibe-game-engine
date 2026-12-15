# REQ-EDITOR-221: A selected entity is outlined with the meshes of the entities under it

| Field | Value |
|---|---|
| ID | REQ-EDITOR-221 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #794 |
| Crates | `vibe-editor` |

## Requirement

The outline of the selection in the viewport SHALL go around the meshes of every selected entity and of every entity under a selected entity.

## Rationale

The outline went around the meshes of the selected entities only (REQ-EDITOR-071, criterion 6). An entity is often a parent without a mesh of its own: in the demo's courtyard the `Gate` is a collider whose model is its child `GateModel`. Selecting `Gate` showed the gizmo and no outline, so the user could not see what the selection moves. A selected entity moves, turns and scales everything under it, and the outline shows that.

## Acceptance criteria

1. With a parent that has no mesh selected, the outline goes around the meshes of its children and of their children.
2. A child that is hidden in the viewport (REQ-EDITOR-113) is not outlined, as it is not drawn.
3. A circle of parents does not make the editor loop: each entity is outlined once.

## Verification

`req_editor_221_a_parent_is_outlined_with_the_meshes_under_it` in `crates/vibe-editor/tests/viewport_renderer/overlays.rs` draws a parent without a mesh with a ball under it and finds the outline around the ball; `req_editor_221_*` in `crates/vibe-editor/src/session/outline.rs` checks which entities are outlined.
