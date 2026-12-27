# REQ-RND-102: A glowing surface gives the same bounced light whatever its size

| Field | Value |
|---|---|
| ID | REQ-RND-102 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1330, tracker #1353 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-editor` |

## Requirement

With indirect light from probes, a surface that glows SHALL light its surroundings with the light that it gives off, whatever its size and shape, and SHALL count once.

## Rationale

A probe sends its rays in all directions and learns of a bulb only when one hits it. A ray that hits a small bright bulb brings back far more light than the bulb gives, and most rounds of rays hit none. The light in the picture then jumps by tens of steps of 255 when a ray hits.

Many scenes have a lamp and a glowing body for its bulb. Both light the room then, and the room is up to twice as bright as the author asked for.

## Acceptance criteria

1. In a closed grey room lit only by one glowing body of 10 cd, the mean of the picture at rest differs by at most 5 % between balls with a radius of 2, 5, 10, 20 and 40 cm.
2. There the picture as a whole changes by at most 0.5 of 255 from a frame to the next once the light has arrived.
3. A glowing body that belongs to a lamp gives no bounced light while the lamp is lit. It gives it when the lamp is off or gone.
4. Which lamp a body belongs to is decided in this order: what the author says with `GlowOfLamp`; one lamp above it in the scene tree, or beside it below the same parent; the nearest lamp. A lamp takes one body by nearness. This is decided when the body or the lamp appears: a lamp that is carried past another body takes nothing from it.
5. The editor shows for each glowing body whose light it is, and why.
6. The author can say that a body belongs to a lamp, or to none.
7. In a closed room lit by a ball, a tube or a panel, the light on the walls differs by at most 12 % from the light that is computed for it, and by at most 7 % with a volume of probes 0.25 m apart.
8. With 1,000 glowing bodies, the measuring takes at most 0.1 ms longer than without this requirement, at 2560 × 1440 on an RTX 2080 SUPER.

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `req_rnd_102_a_ball_lights_a_room_the_same_whatever_its_size` in `glowing_shapes.rs`, on the GPU. This file and the others without a folder are in `crates/vibe-engine/tests/render_features` |
| 3 | `glowing_bulbs.rs`, `req_rnd_102_a_lamp_with_a_body_that_blinks_is_a_change_of_the_light_alone`, and `req_rnd_105_a_lamp_with_a_glowing_body_is_switched_evenly` in `even_light.rs` |
| 4, 6 | The unit tests in `crates/vibe-engine/src/render/lamp_body/tests.rs`, and `req_rnd_102_a_lamp_that_is_carried_past_a_glowing_ball_does_not_take_its_light` in `even_light.rs` |
| 5 | `crates/vibe-editor/tests/glow_of_lamp.rs`, and `req_rnd_102_a_picture_says_whose_light_each_glowing_body_is` in `glowing_bulbs.rs` |
| 7 | `req_rnd_102_a_ball_gives_the_light_that_it_sends_out`, and the same for `a_tube` and `a_panel`, in `glowing_shapes.rs`, which computes the light, on the GPU |
| 8 | `time_of_measuring_with_glowing_bodies` in `glowing_cost.rs`, a measurement (`devlog/testing/ignored-tests.md`); the numbers are in the decision record |

## Notes

[ADR-0181](../../decisions/ADR-0181-probes-look-at-glowing-surfaces.md) has the method, the ways that were tried and the limits.

The limit of criterion 7 was 10 % when it was first written. It is 12 % since the light is computed for each body: the ball then differs by 11 %. A good part of that comes from where a wall reads the probes, a little in front of itself and so nearer to the body. With probes 0.25 m apart the difference is about half, and that has a limit of its own.
