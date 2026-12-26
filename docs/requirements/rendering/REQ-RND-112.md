# REQ-RND-112: The picture is steady while the camera turns

| Field | Value |
|---|---|
| ID | REQ-RND-112 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1496, tracker #1353 |
| Crates | `vibe-renderer` |

## Requirement

While the camera turns through a scene in which nothing else changes, no part of the picture SHALL change at once.

## Rationale

A player turns the camera all the time. In a street at night, the glow of distant lamps flickered then, though it was steady with a still camera.

## Acceptance criteria

A jump is what the tool `vibe-benchmark stability` counts as one: the mean of a part of 24 × 24 pixels changes from one frame to the next by more than 2 of 255, and stands out four times from the frames around it.

1. In the street of the tool, at 1920 × 1080 with temporal smoothing, a turn of 5 degrees a second in either direction has no jump: not when it begins, not on the way and not when it comes to rest.
2. While the camera turns by more than a pixel in each frame, the light that a lamp of 2 or 2.8 pixels gives to bloom changes by at most 9 % of it from one frame to the next.
3. A lamp leaves no light on what is behind it: when the camera goes aside, a lamp of 1 to 2.8 pixels gives bloom at most 1.2 times its light.
4. Criteria 1 to 7 and 10 of [REQ-RND-103](REQ-RND-103.md) hold as before.
5. It adds at most 0.05 ms to the smoothing at 2560 × 1440 on an RTX 2080 SUPER.

## What is not covered

- Faster turns and walks. They are measured in the decision record. A turn of 20 degrees a second has 6 jumps of up to 3.6, where bright walls come in at the upper edge, and a walk along the street has 3 or 4, of a lit wall at the right edge.
- A turn of 3 degrees a second has up to 2 jumps of 2.2.
- Lamps of less than a pixel. [REQ-RND-103](REQ-RND-103.md) has them, from criterion 11 on.

## Verification

| Criterion | How |
|---|---|
| 1 | Measured with the tool: the walk `turn` of `tools/benchmark/stability/street.json` from eight starts, and backwards from four. The numbers are in the decision record |
| 2 | `req_rnd_112_the_glow_of_a_lamp_is_steady_while_the_camera_turns` in `crates/vibe-engine/tests/render_features/small_lamps.rs` |
| 3 | `req_rnd_112_a_lamp_leaves_no_light_on_the_wall_behind_it`, there |
| 4 | The tests of REQ-RND-103 |
| 5 | Measured by hand; the numbers are in the decision record |

## Notes

[ADR-0194](../../decisions/ADR-0194-true-brightness-of-lamps-in-motion.md) has the cause, the ways that were tried and the limits.
