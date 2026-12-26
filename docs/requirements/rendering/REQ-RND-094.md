# REQ-RND-094: Lamps and the shadows of the sun are seen in the fog

| Field | Value |
|---|---|
| ID | REQ-RND-094 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issues #762 and #1389 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-editor` |

## Requirement

When a game asks for it, lit exponential fog SHALL show the light of point and spot lamps with the shadows of their maps, and SHALL lack the light of the sun where the sun's shadow maps keep it away, in the same way for everything that is seen through the fog.

## Rationale

A lamp in haze has a cone, and its light tells the player how thick the air is. Without it a street at night looks as if it had no air, and fog inside a building shines in a sun that does not get there.

## Acceptance criteria

1. The haze around a lamp without shadows has the light of the integral along the ray within 2 %, from 0.15 m beside the lamp outwards.
2. Under a lid with a rim, less than 1 % of the light of the lamp gets to the air above the lid.
3. A lamp that goes off is dark in the same frame. A lamp that comes on is complete in its first frame.
4. With 17 lamps for 16 patches, a lamp that gains a patch changes no pixel by more than 3 % of the brightest one while its light grows in steps of 0.5 %.
5. A wall, glass, a sprite, world text and level water at one place have the same light in the air before them, within 3 %.
6. The light is finite with the camera inside the radius of a lamp and at its middle.
7. The light of several lamps is the sum of the light of each, within 0.5 % of the brightest pixel, also where their patches overlap.
8. Under a roof that covers the view, the fog has less than 3 % of its light from the sun. In the open it has the light it had before, within 1 %. Behind a wall that hides a low sun, no pixel is below 0, and less than 1 % of the light of the open fog is left.
9. It is off by default. Off, there is no pass for it, and every picture stays the same in every byte.
10. The edge of a shadow of the sun in the air has no stripes: beside a roof with a straight edge, the light in every column of the finished picture is within 2 of 255 of the exact one.
11. Air that comes into view behind a surface, in a step of the camera or when the surface goes away, is right in its first frame, within 0.5 of 255.

## Verification

| Criterion | How |
|---|---|
| 1 to 8 | The `req_rnd_094_*` cases in `crates/vibe-engine/tests/render_features/lit_air.rs` |
| 4 | Also the unit tests in `crates/vibe-renderer/src/lit_air/tests.rs`: the choice of lamps, and their shares while the camera turns |
| 9 | `req_rnd_094_off_has_no_pass`, and `scripts/same_pictures.sh` against the commit before |
| 10 | `req_rnd_094_the_edge_of_a_shadow_in_the_air_has_no_stripes` in `crates/vibe-engine/tests/render_features/beams.rs` |
| 11 | `req_rnd_094_air_that_comes_into_view_is_right_at_once`, there |
| The sky | Inspection: `skybox.wgsl` reads the same `lit_air_before` |

## Notes

[ADR-0174](../../decisions/ADR-0174-light-of-lamps-in-the-air.md) has the method, the costs and the limits; [ADR-0190](../../decisions/ADR-0190-the-light-around-the-air.md) has the edges of shadows. A lamp without a shadow map lights the air through walls.
