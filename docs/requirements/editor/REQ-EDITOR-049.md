# REQ-EDITOR-049: Escape gives up a gizmo drag

| Field | Value |
|---|---|
| ID | REQ-EDITOR-049 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #125 |
| Crates | `vibe-editor` |

## Requirement

Pressing Escape during a gizmo drag SHALL put back the transform the entity had when the drag began and SHALL record no undo step.

## Rationale

A drag that goes wrong could only be finished and then undone, which adds a step to the history and leaves the scene marked as changed. Escape is the usual key to give up a drag.

## Acceptance criteria

1. Escape during a drag gives the entity the transform from before the drag.
2. No undo step is recorded, and a scene without unsaved changes stays without them.
3. Until the button is released, moving the pointer changes nothing. Releasing it changes no transform and no selection.
4. The next drag works as usual.
5. Escape with no drag changes nothing in the scene.

## Verification

`req_editor_049_escape_gives_up_a_gizmo_drag` and `req_editor_049_escape_without_a_drag_changes_nothing` in `crates/vibe-editor/tests/viewport_tools/keys.rs`.

## Notes

The session operation is `EditorSession::cancel_transform_drag`. A drag of several entities puts all of them back (REQ-EDITOR-062). The key press is used up by the drag, so it does not reach another part of the interface in the same frame.
