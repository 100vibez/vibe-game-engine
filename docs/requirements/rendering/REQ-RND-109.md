# REQ-RND-109: The light in the air is that of its surroundings

| Field | Value |
|---|---|
| ID | REQ-RND-109 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1390 |
| Crates | `vibe-renderer` |

## Requirement

Where a scene has both light in the air and indirect light from probes, lit exponential fog SHALL be lit by the light that arrives at its place, as far as the probes know it, and by the light of the open sky elsewhere.

## Rationale

The fog had the light of the open sky everywhere. A room without a window glowed as bright as the fog outside, and in a public test room with windows the air was 38 % to more than 4,000 % brighter than the path-traced one.

## Acceptance criteria

1. In a closed room without lamps, the fog has less than 1 % of the light of the same fog in the open.
2. Over wide ground of the colour `c`, the light in the air is that of the sky times `(1 + c) / 2`, within 5 %.
3. In a level walk of 5 cm in a frame, at half the height of a hall that is the same everywhere and larger than the grid of the probes, with the probes at rest, no frame changes the light of the air by more than 1 / 255 of that of the open fog, and no part of the finished picture (16 × 9 parts) by more than 0.5 of 255. The same holds near its floor for a slow turn from 1 degree below the horizon to 1.5 degrees above it.
4. The bounced light of a lamp comes into the air of a closed room and leaves it in steps no larger than those on its walls, and no larger share of it stays.
5. While the probes gather, no part of the finished picture changes in a frame by more, through the air, than the scene allows bounced light with `SceneBouncedLight::largest_step`. A smaller step makes the change smaller. This holds for the light and the share of a probe. What a probe sees through a wall until its depths are measured is not held (#1462, #1455).
6. Every pixel is finite and not below 0.
7. Without light in the air, every picture stays the same in every byte. With it and without probes, the fog keeps the light of the open sky; only the shadow of the sun in it changes, by criterion 10 of REQ-RND-094.
8. In a closed room with walls of 0.2 m, held by one grid of probes, below a bright sky and in fog of 0.04 per metre, a walk of 5 cm in a frame shows no outline and no change in a frame of more than 2 of 255 through the air on a wall that has 2 % of the light of the sky or more and is exposed to middle grey.
9. With probes and no lamp in view, the light in the air takes at most 1.05 ms of a frame at 2560 × 1440 on an Apple M5 without other work.
10. In a dark room with a door of 2 × 2.2 m to the open, 5 m before the camera, in fog of 0.04 per metre, a step aside of 1 cm in a frame changes no pixel by more than 2 of 255 in a frame beyond what the outline of the door itself moves, with the fog behind the door at middle grey.

## Verification

| Criterion | How |
|---|---|
| 1 to 6, 8 | The `req_rnd_109_*` cases in `crates/vibe-engine/tests/render_features/light_around_air.rs` |
| 3 | Also the unit tests in `crates/vibe-renderer/src/gi/reach.rs`: a walk of 200 m, and the border of the grid |
| 7 | The first half: `scripts/same_pictures.sh` against the commit before. None of its pictures has light in the air, so the second half is not verified by a kept picture |
| 10 | `req_rnd_109_the_air_beside_a_door_does_not_step` in `crates/vibe-engine/tests/render_features/air_beside_a_door.rs` |
| 9 | Measured by hand: whole frames with and without the light in the air, in ADR-0190. **Not met in one view:** up to the sky from a street, in fog of 0.04 per metre, it takes 1.14 ms. No test holds it (#1512) |

## Notes

[ADR-0190](../../decisions/ADR-0190-the-light-around-the-air.md) has the method, the comparison with path-traced pictures, the costs and the limits. It builds on [REQ-RND-094](REQ-RND-094.md).
