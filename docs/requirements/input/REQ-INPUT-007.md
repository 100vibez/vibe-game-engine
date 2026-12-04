# REQ-INPUT-007: The fly camera turns with the mouse

| Field | Value |
|---|---|
| ID | REQ-INPUT-007 |
| Area | Input |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #51; `fly_camera_system` in `crates/vibe-engine/src/render/camera_controls.rs` |
| Crates | `vibe-engine` |

## Requirement

The camera moved by `FlyCameraPlugin` SHALL turn left and right and up and down with the movement of the mouse while a configurable mouse button is held.

## Rationale

`fly_camera_system` reads the `Keyboard` resource only. It moves the camera along its own forward and right directions and along the world's up direction, and never changes the rotation of the camera's `Transform`. The camera keeps the direction it has in the scene, so the user cannot look at anything that is not already in front of it. `FlyCameraPlugin` is in the prelude, and the quick-start guide offers it "to move around a scene while developing".

## Acceptance criteria

1. With the button held, a mouse movement to the right turns the camera to the right about the world's up axis, and a movement to the left turns it to the left.
2. With the button held, a mouse movement up turns the camera up and a movement down turns it down.
3. The angle is the mouse delta in pixels times a sensitivity from `FlyCameraSettings`; it does not depend on the frame time.
4. The up and down angle stays within 89 degrees of the horizon, and the camera's right direction stays horizontal after any sequence of movements.
5. With the button not held, mouse movement does not change the rotation.
6. After a turn, the forward key moves the camera along its new forward direction.
7. `FlyCameraSettings` has the button, default the right button, and the sensitivity. The keys and speeds of today keep their meaning and their defaults.
8. A camera with any rotation in the scene does not jump when the button is first pressed.

## Verification

To be written. Unit tests in the test module of `crates/vibe-engine/src/render/camera_controls.rs`, named `req_input_007_*`: a world with a camera entity and the `Keyboard`, `Mouse`, `Time` and `FlyCameraSettings` resources; the test feeds `Mouse::process_motion` and `Mouse::process_button`, runs `fly_camera_system` and asserts the rotation and the position.

## Notes

This is a requirement of the engine and not of an example: `FlyCameraPlugin` is defined in `vibe-engine`, exported in its prelude and described in the documentation. It is filed under Input because it is the engine's only ready-made input behaviour and the rendering area is being written elsewhere (issue #86); it may be moved.

Design choice: the camera turns while a button is held, so the cursor stays free and no cursor grab is needed. The alternative is to grab the cursor and turn on every movement; `vibe-core` and `vibe-input` have no function to grab the cursor, and that mode needs the raw motion of REQ-INPUT-003.

The turn reads `Mouse::delta`, so it is only correct once REQ-INPUT-002 holds.

`fly_camera_system` moves the first entity that has a `Camera`, whatever its `is_active` value. Which camera counts as active belongs to the renderer requirements (issue #86).
