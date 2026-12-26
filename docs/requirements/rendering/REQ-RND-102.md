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

1. In a closed grey room lit only by one glowing body of 60 cd, the mean of the picture at rest differs by at most 5 % between balls with a radius of 2, 5, 10, 20 and 40 cm.
2. There the picture as a whole changes by at most 0.5 of 255 from a frame to the next once the light has arrived.
3. A glowing body that belongs to a lamp gives no bounced light while the lamp is lit. It gives it when the lamp is off or gone.
4. Which lamp a body belongs to is decided in this order: what the author says with `GlowOfLamp`; one lamp above it in the scene tree, or beside it below the same parent; the nearest lamp. A lamp takes one body by nearness. This is decided when the body or the lamp appears: a lamp that is carried past another body takes nothing from it.
5. The editor shows for each glowing body whose light it is, and why.
6. The author can say that a body belongs to a lamp, or to none.
7. In a closed room lit by a ball, a tube or a panel, the light on the walls differs by at most 10 % from the light that is computed for it.
8. With 1,000 glowing bodies, the measuring takes at most 0.1 ms longer than without this requirement, at 2560 × 1440 on an RTX 2080 SUPER.

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `crates/vibe-engine/tests/render_features/glowing_bulbs.rs`, on the GPU |
| 3 | The same file, and `req_rnd_105_a_lamp_with_a_glowing_body_is_switched_evenly` in `even_light.rs` |
| 4, 6 | The unit tests in `crates/vibe-engine/src/render/lamp_body/tests.rs`, and `req_rnd_102_a_lamp_that_is_carried_past_a_glowing_ball_does_not_take_its_light` in `even_light.rs` |
| 5 | `crates/vibe-editor/tests/glow_of_lamp.rs` |
| 7 | `crates/vibe-engine/tests/render_features/glowing_shapes.rs`, on the GPU |
| 8 | Measured by hand; the numbers are in the decision record |

## Notes

[ADR-0181](../../decisions/ADR-0181-probes-look-at-glowing-surfaces.md) has the method, the ways that were tried and the limits.
