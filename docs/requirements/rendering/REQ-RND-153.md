# REQ-RND-153: The border of a reflection on the screen is as wide as the cone of the surface's lobe

| Field | Value |
|---|---|
| ID | REQ-RND-153 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1318, found in the first drive of the mountain road (#1589) and in the fixtures of 23 December |
| Crates | `vibe-renderer` |

## Requirement

Where a surface shows a reflection from the screen beside the reflection of the sky or of a probe, the border between the two SHALL be as wide as the cone of the surface's lobe there, at the levels of hardware that have the picture of the reflection (medium and above). A surface that is close to a mirror SHALL keep the border as sharp as the search found it. The rays that leave one surface SHALL NOT be mixed into the reflection of another surface that it stands on or in front of. The lowest level SHALL do without the picture of the reflection and send rays only from surfaces whose cone is narrow enough for a sharp border to be nearly right.

## Rationale

The search for a reflection on the screen follows one ray for each traced pixel, along the mirror direction of the pixel's normal, and answers hit or no hit. Since REQ-RND-079 the light of a hit is read as wide as the cone of the lobe, but the answer itself was mixed over the four nearest rays at most. On a floor of roughness 0.4 the mirror image of a wall was blurred and ended in a step from one pixel to the next: an outline in a blurred picture. On a curved or bumpy surface, where the rays of neighbours go apart, the hits were islands with hard edges: the paint of a car showed tree crowns as blotches, and a door carried the outline of what it mirrored (issue #1318). The example of the mountain road held its reflections to the water alone, with a limit of roughness of 0.30, for that reason.

## Acceptance criteria

1. A metal floor of roughness 0.4 in front of a glowing wall that ends in a straight vertical edge, at the medium and at the high level: along a row of the floor, the mirror image of the edge goes from 10 % to 90 % of its step over at least half the width of the cone there, and no step between two neighbouring pixels is more than 12 % of the whole. (Before, at the medium level: 26 % in one step.)
2. The same floor at roughness 0.05: the border is at most 3 pixels wide, at both levels.
3. A dark polished body that stands on the floor of criterion 1: on the row of the floor just under the top of the body's outline, from 4 pixels beside it, the floor differs from the picture without the body by less than 5 %. No ray of the floor there meets the body, and the body's mirror image and the light at the hits are out of reach: only the rays that leave the body could change it.
4. The criteria of REQ-RND-079 keep passing: a small bright light is spread by a rough floor, and a mirror stays sharp.
5. At the lowest level the reflections have no picture of their own and draw nothing for it, and the search sends rays from surfaces up to roughness 0.15, where the cone is under a tenth of the length of the ray.
6. Settings that were written before the choice existed read with it on.
7. A metal ball of roughness 0.3 beside a lamp that glows, at the medium level: on the part of the ball that faces the lamp, the largest step of light between two neighbouring pixels is under a quarter of what it is without the picture of the reflection. (Measured: a fourteenth.)

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_153_a_rough_floor_shows_an_edge_as_wide_as_its_cone` in `crates/vibe-engine/tests/render_features/reflection_borders.rs` |
| 2 | `req_rnd_153_a_mirror_keeps_an_edge_sharp` |
| 3 | `req_rnd_153_a_body_does_not_change_the_floor_beside_it` |
| 4 | `reflection_cones::req_rnd_079_*` |
| 5 | `the_lowest_level_does_without_the_picture_and_takes_near_mirrors_only` in `crates/vibe-renderer/src/ssr/settings.rs`; `req_rnd_153_the_lowest_level_draws_no_picture_of_the_reflection` in `reflection_borders.rs` |
| 6 | `settings_from_before_the_borders_read_with_them` in `crates/vibe-renderer/src/ssr/settings.rs` |
| 7 | `req_rnd_153_a_ball_shows_a_lamp_without_torn_edges` in `reflection_borders.rs` |

## Notes

The width of the cone is that of REQ-RND-079: `2 · L · tan(2 · atan(roughness²))` pixels, with `L` the length of the ray on the screen. How it is reached is in ADR-0224.

Beside the foot of a body that stands on a rough floor, the blurred mirror image of the body reaches the floor as wide as the cone of the rays around, which can be wider than the lobe there would take it: the mean is over the rays of neighbouring pixels, and near a contact those are shorter than the pixel's own. This follows from the method and has not been measured.

A second layer of a material, such as a clear coat, asks for its own reflection with its own roughness at one place in the resolve (`reflection_of` in `ssr_resolve.wgsl`). This requirement does not add that layer.
