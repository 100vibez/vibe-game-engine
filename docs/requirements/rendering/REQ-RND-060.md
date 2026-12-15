# REQ-RND-060: Reflection probes follow changes of the scene and of the light, without drawing every frame

| Field | Value |
|---|---|
| ID | REQ-RND-060 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #763; `docs/decisions/ADR-0095-reflection-probes.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A reflection probe SHALL be drawn again after its box, a still object, the colour of a still surface, a light or the sky changed, one side in a frame at most, and SHALL NOT be drawn while nothing of these changes; walking from one box into another SHALL show no jump.

## Rationale

A probe that is drawn once shows a lamp that is switched off as still burning. A probe that is drawn in every frame costs a drawing of the scene in every frame. Boxes overlap where rooms meet, and a reflection that switches from one probe to the next at a line is seen as a jump.

## Acceptance criteria

1. After the first probe appears in a scene, it is read within 7 frames.
2. After a lamp that lights the room is switched off, the reflection of the wall that it lit loses at least 90 % of the change within 7 frames for a single probe.
3. After the probe is read, 30 frames in which nothing changes draw no side of it (the number of draw calls of the frame is that of a frame without the capture).
4. In two rooms side by side with a door between them and a probe in each, along a line through the door in 21 steps of 0.1 m, no step changes the light of a metal floor with a roughness of 0.35 by more than 25 %. (Without the border, the gap between the boxes shows the sky, a step of 60 %.)

## Verification

Tests in `crates/vibe-engine/tests/render_features/reflection_probes.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_060_a_new_probe_is_read_within_seven_frames` |
| 2 | `req_rnd_060_a_lamp_that_goes_out_takes_its_reflection_with_it` |
| 3 | `req_rnd_060_a_still_scene_draws_no_side` |
| 4 | `req_rnd_060_walking_between_boxes_shows_no_jump` |

## Notes

With light probes on, the light that they settle into after a change reaches the probes in a second capture two seconds after the last change (ADR-0095).
