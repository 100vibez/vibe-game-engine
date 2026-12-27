# REQ-RND-110: A room has the light of its place at every distance

| Field | Value |
|---|---|
| ID | REQ-RND-110 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issues #1462 and #1455 |
| Crates | `vibe-renderer` |

## Requirement

With `indirect_light` set to `IndirectLight::Probes`, a surface in a scene of any size SHALL have the light that arrives at its place, at every distance from which the camera can see it and without a volume of probes placed by hand.

## Rationale

A closed room more than 26 m from the camera was full of daylight, and the bright part moved with the player. A room beside a patch of sun was up to 88 % too bright. A game maker met both with the defaults.

## Acceptance criteria

1. In a closed hall of 6 × 4 × 108 m on a plain under an even sky, a grey board has less than 1 % of the light that it has in the open, at every distance from 12 to 106 m.
2. In the same hall with windows, and in a sunlit room of 6 × 4 × 24 m, the light of each measured place is within 25 % of the path-traced light.
3. With the probes at rest before, no part of the finished picture (16 × 9 parts) changes in a frame by more than 0.5 of 255 beyond what the movement itself shifts: on a walk of 5 cm in a frame through the hall with windows, during a jump of 1.2 m in a closed hall of 60 × 30 × 240 m, and when a camera 20 m above a land with houses turns or tilts by 0.25 degrees in a frame.
4. A scene has at most 11,616 probes, and at most 1,024 are measured in a frame.

## Verification

| Criterion | How |
|---|---|
| 1, 3 | The `req_rnd_110_*` cases in `crates/vibe-engine/tests/render_features/far_rooms.rs` |
| 2 | The hall: `req_rnd_110_the_light_of_a_far_room_is_that_of_the_path_tracer` in the same file. The sunlit room is measured by hand (ADR-0191): 17 of 18 places are within 23 %, and one is 25.3 % too bright, so this criterion is not fully met |
| 2, orthographic views | `req_editor_144_an_orthographic_view_has_the_light_of_perspective` in `crates/vibe-editor/tests/viewport_renderer/view.rs` compares them with perspective; `req_rnd_110_an_orthographic_camera_looks_from_before_the_nearest_object` in `crates/vibe-renderer/src/pass/indirect_light_pass/surfaces.rs` |
| 4 | The sizes of the buffers in `crates/vibe-renderer/src/gi/surfaces/tables.rs` |

## Notes

[ADR-0191](../../decisions/ADR-0191-probes-at-the-surfaces-around-the-camera.md) has the method, the measurements and the limits.
