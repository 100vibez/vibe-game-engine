# REQ-EDITOR-004: The camera of the viewport is moved with the pointer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-004 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | `docs/decisions/ADR-0002-editor-ui-toolkit.md`; issue #67 |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL let the user orbit, pan and zoom the camera with the pointer, and SHALL leave the camera unchanged by a drag without the Alt key.

## Rationale

The bindings are those of the old interface, so that nothing changes for the user during the migration. A drag without Alt is kept free for selecting and for the transform tools (issue #72).

## Acceptance criteria

1. Alt and a drag with the left button orbits the camera: its position changes and its distance to the focus point does not.
2. Alt and a drag with the middle button pans: the camera moves and its distance to the focus point does not change.
3. Alt and a drag with the right button changes the distance to the focus point.
4. The scroll wheel over the viewport changes the distance; scrolling up moves the camera closer.
5. A drag with the left button without Alt does not change the camera.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/shell.rs`, named `req_editor_004_*`. They send pointer and wheel events to the viewport pane and read the camera of the session.

## Notes

The keys F (focus on the selection) and Home (reset) belong to issue #73. Focus is also a button of the viewport's toolbar (REQ-EDITOR-028).
