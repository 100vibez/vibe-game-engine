# REQ-RND-056: Near the horizon, the background shows the sky without a picture as sharp as the model gives it

| Field | Value |
|---|---|
| ID | REQ-RND-056 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #769; REQ-RND-054; REQ-RND-055; `docs/decisions/ADR-0074-a-table-of-the-sky-seen-from-the-ground.md` |
| Crates | `vibe-renderer` |

## Requirement

Within a degree of the horizontal, the background SHALL show a `Skybox` without a picture with the light that the model of the air gives for the direction of each pixel, so that a floor that reaches the horizon meets the sky without a line.

## Rationale

The change from the haze of the horizon to the ground below it happens within about half a degree (REQ-RND-054). The background showed the sky from its cube map, whose texels span 0.45 degrees at the horizon: the texel above the horizontal and the one below were blended over the whole band. With the sun at 45 degrees, the sky from 0.1 degrees above the horizontal to the horizon of the ground below it was up to 6 % darker than the model and too red (a ratio of red to green of 0.96 in place of 0.84).

Since surfaces are seen through the air (REQ-RND-055), a floor that reaches the horizon fades into the same haze. A flat floor ends at the horizontal, where the background showed that blend: a thin line, 1 % darker than the floor below it and the sky above it, and redder (issue #769, screenshots in pull request #768).

## Acceptance criteria

1. With the sun at 45 degrees and a view along the horizon 90 degrees from the sun, seen from 2 m with 0.0093 degrees per pixel, every row from 1 degree above the horizontal to 1 degree below it has a luminance within 2 % of the model's for the direction of its middle, and ratios of red to green and of blue to green within 0.02 of the model's. Rows within 0.02 degrees of the horizon of the ground (0.1016 degrees below the horizontal, seen from the viewer of the sky 10 m above it) are left out. The model is that of REQ-RND-054, computed without tables.
2. Under the same sun, with a matt floor of albedo 0.2 that reaches 200 km from the camera, no row within a degree of the horizontal is darker than the darker of the rows 0.05 degrees above and below it by more than 0.5 %.

## Verification

Tests in `crates/vibe-engine/tests/render_features/sky_table.rs`; the model is in `crates/vibe-engine/tests/render_features/air_model.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_056_the_sky_near_the_horizon_is_as_sharp_as_the_model` |
| 2 | `req_rnd_056_a_floor_meets_the_sky_without_a_line` |

## Notes

The background reads a table of the sky seen from the ground, by latitude and longitude around the viewer, with rows closer together near the horizon (Hillaire 2020, section 5.3; ADR-0074). The rows nearest the horizon lie 0.008, 0.07, 0.20 and 0.39 degrees from it. The light on surfaces and the reflections still come from the cube map, whose horizon is as soft as before.

Measured on an Apple M5: every row of criterion 1 within 0.5 % of the model in luminance and 0.003 in colour, and a deepest dip of 0.15 % in criterion 2. With the cube map, 29 of 212 rows of criterion 1 failed, by up to 5.6 % in luminance and 0.11 in the ratio of red to green, and criterion 2 measured a line 1.0 % deep.
