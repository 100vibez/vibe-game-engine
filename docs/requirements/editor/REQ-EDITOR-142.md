# REQ-EDITOR-142: The camera of the viewport flies with the right button and the keys, at a speed the wheel changes

| Field | Value |
|---|---|
| ID | REQ-EDITOR-142 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Viewport" |
| Crates | `vibe-editor` |

## Requirement

While the right button is held over the viewport without Alt, moving the pointer SHALL turn the camera where it stands and the keys W, A, S, D, Q and E SHALL fly it forward, left, back, right, down and up at the camera speed; the wheel turned while flying SHALL change the camera speed instead of the distance, and the speed SHALL be shown and chosen in the viewport.

## Rationale

The camera could only orbit, pan and zoom around a point (REQ-EDITOR-004). Walking through a level, looking at a room from inside or following a corridor needs a camera that flies; shipped editors give it to the right button with the keys of games.

## Acceptance criteria

1. A drag with the right button without Alt turns the camera around its own position: its position does not change; a drag to the right turns the view to the right, a drag down turns it down.
2. While the right button is held, W, S, A, D, E and Q move the camera along its forward direction, its right direction and the world's up direction, by the speed times the time of the frame; the tools of Q, W, E and R (REQ-EDITOR-043) are not chosen while flying.
3. While the right button is held, the wheel multiplies the speed by 1.25 per line up and divides it per line down, between 0.1 and 100 m/s; the distance to the focus point does not change.
4. The camera speed pill shows the speed in m/s; its menu sets it with a slider and with preset speeds.
5. A right click without a drag still opens the context menu (REQ-EDITOR-053); Alt and the right button still zoom (REQ-EDITOR-004).

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/viewport_tools/camera.rs`, named `req_editor_142_*`, and unit tests `req_editor_142_*` of the camera in `crates/vibe-editor/src/viewport.rs`.
