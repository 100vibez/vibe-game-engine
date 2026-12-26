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
3. In a walk of 5 cm in a frame through a hall that is the same everywhere and larger than the grid of the probes, with the probes at rest, no frame changes the light of the air by more than 1 / 255 of that of the open fog, and no part of the finished picture (16 × 9 parts) by more than 0.5 of 255.
4. The bounced light of a lamp comes into the air of a closed room and leaves it in steps no larger than those on its walls, and no larger share of it stays.
5. While the probes gather, no part of the finished picture changes in a frame by more, through the air, than the scene allows bounced light with `SceneBouncedLight::largest_step`. A smaller step makes the change smaller.
6. Every pixel is finite and not below 0.
7. Without light in the air or without probes, every picture stays the same in every byte.

## Verification

| Criterion | How |
|---|---|
| 1 to 6 | The `req_rnd_109_*` cases in `crates/vibe-engine/tests/render_features/light_around_air.rs` |
| 3 | Also the unit tests in `crates/vibe-renderer/src/gi/reach.rs`: a walk of 200 m, and the border of the grid |
| 7 | `scripts/same_pictures.sh` against the commit before |

## Notes

[ADR-0190](../../decisions/ADR-0190-the-light-around-the-air.md) has the method, the comparison with path-traced pictures, the costs and the limits. It builds on [REQ-RND-094](REQ-RND-094.md).
