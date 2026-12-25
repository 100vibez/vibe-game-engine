# REQ-RND-076: Bloom spreads a part of all light, without a threshold and without adding light

| Field | Value |
|---|---|
| ID | REQ-RND-076 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #969, found in #922; `docs/decisions/ADR-0126-bloom-without-a-threshold-that-adds-no-light.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With the default `BloomSettings`, the renderer SHALL spread a fixed part of the light of every pixel into a glow around it, whatever its brightness, and SHALL take the light of the glow from the picture, so that bloom adds no light to it. Under temporal smoothing the glow SHALL also have the light that the smoothing took from small bright things (REQ-RND-103).

## Rationale

Bloom took only the light above 1.0 after the exposure and added 0.04 of the sum of its five blurred levels to the picture. In the demo's daylit Courtyard, exposed at EV100 13, the brightest regions have 0.3 to 0.45 (the sky and the sunlit walls) and 0.04 % of the pixels reach 1.0: turning bloom on changed the picture by 0.08 levels of 255 on average, less than two runs of the same program differ (issue #969). Physically, a lens scatters a small part of all light, not only of the light above a level, and the published method that the bloom follows has no threshold (Jimenez 2014). Adding the glow on top of the picture also made a picture with bloom brighter than one without, by 0.2 of the light of an even area once the threshold is gone.

## Acceptance criteria

1. In a picture of a wall of 0.2 with a square of 1.6 in it (3 stops brighter), bloom brightens the wall 0.15 m beside the square by at least 4 levels of 255.
2. A square of 0.8, below the old threshold of 1.0, still brightens the wall beside it by at least 1.5 levels.
3. A wall of 0.2 that fills the picture is the same with and without bloom, within 0.5 levels on average.
4. A threshold and a knee can still be set; a knee is at most as wide as its threshold, so that light below the threshold does not get stronger.

## Verification

The pictures of these tests have 270 lines, and the numbers of criteria 1 and 2 were chosen when the glow had five levels at any size, which is a width of 18 % there. Since [REQ-RND-097](REQ-RND-097.md) the default is 4.5 % at any size, so the tests set 18 %. With the default the same pictures give 3.6 and 1.4 levels.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_076_a_highlight_three_stops_above_its_wall_glows` in `crates/vibe-engine/tests/render_features/bloom.rs`, on the GPU |
| 2 | `req_rnd_076_light_below_white_glows_too` in the same file |
| 3 | `req_rnd_076_bloom_adds_no_light` in the same file |
| 4 | `every_setting_of_bloom_changes_the_picture` in `crates/vibe-engine/tests/render_features/settings.rs`, with a threshold of 0.5 so that the knee has one to soften; inspection of `soft_threshold` in `crates/vibe-renderer/src/shaders/bloom.wgsl` |
