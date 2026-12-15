# REQ-RND-054: Below the horizon, the sky without a picture shows the ground of the air, lit by the sun and the sky

| Field | Value |
|---|---|
| ID | REQ-RND-054 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #746; REQ-RND-048; `docs/decisions/ADR-0040-light-in-physical-units.md`; issue #769 |
| Crates | `vibe-renderer` |

## Requirement

Below the horizon, a `Skybox` without a picture SHALL show the ground of its air: a matt sphere of albedo 0.2 lit by the sun and by the sky, seen from 10 m above it through the air in between.

## Rationale

Where a scene has no floor, the sky below the horizon is what the viewer sees: in the editor, a new scene shows it beyond the end of the grid (issue #746). It looked like a flat brown-grey that met the sky in a hard line.

What the model gives, worked out for issue #746 with the sun at 47.9 degrees and a viewer 10 m above the ground (numbers per lux of sun, `R, G, B` × 10⁻³ cd/m²):

| Direction | Distance to the ground | Light that passes the air | Radiance |
|---|---|---|---|
| Just above the horizon, 90 degrees from the sun | none | 0 | 54, 61, 74 |
| 0.11 degrees below, the ground at the horizon | 7.3 km | 0.59, 0.56, 0.49 | 57, 58, 64 |
| 0.5 degrees below | 1.2 km | 0.92, 0.91, 0.89 | 59, 56, 55 |
| 10 degrees below | 58 m | 0.996 | 59, 56, 53 |

From 10 m the horizon lies 0.1 degrees below the horizontal and 11 km away. The ground is seen through at most 11 km of air: the ground at the horizon keeps about half of its light, and at 0.5 degrees below it the ground keeps nine tenths. The change from the haze of the horizon to the colour of the ground therefore happens within about half a degree: a few pixels in a viewport. That edge is what the model gives for a smooth sphere seen from near its surface; a viewer at sea sees the same sharp horizon on a clear day. The visibility of this air is about 50 km (Koschmieder: 3.9 divided by the extinction at the ground), so the haze of a clear day cannot hide the ground 1 km away.

The colour was not what the model gives. The ground was lit by the sun only, as in the code published with Hillaire (2020). Bruneton and Neyret (2008, equations 14 and 15) light the ground with the sun and with the sky above it. The sky adds a fifth to the light of the sun (REQ-RND-048), and its light is blue: without it, the ground had 0.84 of its luminance, and a ratio of blue to red of 0.76 in place of 0.90. A floor of albedo 0.2 in a scene, which the sky also lights, was brighter and less brown than the ground of the sky beside it.

## Acceptance criteria

1. With the sun at 45 degrees and a view along the horizon 90 degrees from the sun, at each of 3, 1, 0.5 and 0.2 degrees above the horizontal and 0.2, 0.5, 1, 2, 5 and 9 degrees below it, the luminance of the sky is within 5 % of what the model gives, and its ratios of red to green and of blue to green are within 0.03 of the model's. The model is that of Hillaire (2020) with the ground of Bruneton and Neyret (2008), computed without tables for the direction of the middle of each row.
2. Under the same sun and sky, the ground of the sky 27 degrees below the horizon has the luminance of the diffuse part of a matt floor of albedo 0.2 within 5 %: the luminance of the floor less that of a black floor of the same roughness, which is what the floor mirrors.

## Verification

Tests in `crates/vibe-engine/tests/render_features/horizon.rs`; the model is in `crates/vibe-engine/tests/render_features/air_model.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_054_the_horizon_and_the_ground_below_it_are_those_of_the_model` |
| 2 | `req_rnd_054_the_ground_of_the_sky_is_as_bright_as_a_floor_of_its_albedo` |

## Notes

The height of the viewer is fixed at 10 m, because the cube map of the sky is drawn once for all places of the camera. From 2 m the horizon would lie 0.05 degrees below the horizontal in place of 0.1, and the change below it would be narrower still.

The cube map of the sky has 0.45 degrees per texel at the horizon, as much as the change below it. Until issue #769 the background showed the sky from it, and criterion 1 compared the picture with the model read as the cube map is read. The background now reads a table of the sky with more rows near the horizon (REQ-RND-056, ADR-0074), and criterion 1 compares it with the model for the direction of each row: within 0.4 %.

The tests measured the sky within 0.5 % of the model as the cube map was read, and the ground of the sky at 1.01 of the diffuse part of the floor. Before the ground was lit by the sky, they measured the ground 17 % darker than the model and 0.84 of the floor.
