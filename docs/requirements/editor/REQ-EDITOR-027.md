# REQ-EDITOR-027: Each gizmo drag is one undo step

| Field | Value |
|---|---|
| ID | REQ-EDITOR-027 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #72; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

Each gizmo drag that changes a transform SHALL be recorded as exactly one undo step, which puts back the transform the entity had before that drag.

## Rationale

In the old interface a drag records a `TransformChangeCommand`, and the history merges every such command with the one before it when both change the same entity. After a move, a rotate and a scale of one entity a single undo takes back all three, and the drags cannot be undone one by one (issue #47). The new viewport records its own command, which never merges, built from the transform before and after the drag.

## Acceptance criteria

1. After a drag, Undo puts back the transform from before the drag and Redo the one after it.
2. Two drags of the same entity are two steps: one Undo takes back only the second.
3. Nothing is recorded while the button is held; the scene counts as changed when a drag that changed it ends.
4. A drag that ends with the transform it started with records nothing.

## Verification

`req_editor_027_each_drag_is_one_undo_step` in `crates/vibe-editor/tests/viewport_tools.rs` drags the gizmo; `req_editor_027_*` in `crates/vibe-editor/tests/session/viewport.rs` drive the operations of the session that the viewport uses.

## Notes

The session operations are `begin_transform_drag`, `drag_transform` and `end_transform_drag`; the command is `TransformDragCommand`. A drag of several entities is one step for all of them (REQ-EDITOR-062). The Inspector (issue #69) changes transforms through its own command; the two can share one later.
