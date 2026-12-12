# REQ-INPUT-007: The fly camera turns with the mouse

| Field | Value |
|---|---|
| ID | REQ-INPUT-007 |
| Area | Input |
| Priority | Medium |
| Status | Verified |
| Source | Issue #51; `fly_camera_system` in `crates/vibe-engine/src/render/camera_controls.rs` |
| Crates | `vibe-engine` |

## Requirement

The camera moved by `FlyCameraPlugin` SHALL turn left and right and up and down with the movement of the mouse while a configurable mouse button is held.

## Rationale

Before #481, `fly_camera_system` read the `Keyboard` resource only. It moved the camera along its own forward and right directions and along the world's up direction, and never changed the rotation of the camera's `Transform`. The camera kept the direction it had in the scene, so the user could not look at anything that was not already in front of it. `FlyCameraPlugin` is in the prelude, and the quick-start guide offers it "to move around a scene while developing".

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

Unit tests in the test module of `crates/vibe-engine/src/render/camera_controls.rs`. Each makes a world with a camera and the `Keyboard`, `Mouse` and `FlyCameraSettings` resources, feeds `Mouse::process_motion` and `Mouse::process_button`, and runs `fly_camera_system`:

| Criterion | Test |
|---|---|
| 1 | `req_input_007_1_the_mouse_turns_the_camera_right_and_left` |
| 2 | `req_input_007_2_the_mouse_turns_the_camera_up_and_down` |
| 3 | `req_input_007_3_the_angle_follows_the_sensitivity_and_not_the_time` |
| 4 | `req_input_007_4_the_camera_stays_level_and_below_the_limit`, with 10,000 movements |
| 5 | `req_input_007_5_without_the_button_the_camera_does_not_turn` |
| 6 | `req_input_007_6_the_forward_key_follows_the_turn_of_the_same_frame` |
| 7 | `req_input_007_7_the_settings_have_the_button_and_keep_the_keys` |
| 8 | `req_input_007_8_no_camera_jumps_when_the_button_goes_down`, with cameras that are tilted, upside down, or look straight up or down |

## Notes

This is a requirement of the engine and not of an example: `FlyCameraPlugin` is defined in `vibe-engine`, exported in its prelude and described in the documentation. It is filed under Input because it is the engine's only ready-made input behaviour and the rendering area is being written elsewhere (issue #86); it may be moved.

Design choice: the camera turns while a button is held, so the cursor stays free and no cursor grab is needed. The alternative is to grab the cursor and turn on every movement; `vibe-core` and `vibe-input` have no function to grab the cursor, and that mode needs the raw motion of REQ-INPUT-003.

The turn reads `Mouse::delta`, so it is only correct once REQ-INPUT-002 holds.

`fly_camera_system` moves the camera that the frame is drawn from, which REQ-RND-033 defines: an active camera, chosen by the same function as the renderer's.

**As built (#481).** The settings are `turn_button` and `turn_sensitivity`, in radians for each pixel, 0.003 by default. A camera that is tilted in the scene keeps its tilt, and one that looks further up or down than 89 degrees stays there until it is turned back towards the horizon: levelling it or moving it to the limit would be the jump that criterion 8 forbids. Criterion 4 therefore holds for every camera that starts level and within the limit.

The rotation is that of the camera's own `Transform`, as the movement with the keys already was. For a camera with a turned parent, "the world's up axis" is the up axis of the parent.
