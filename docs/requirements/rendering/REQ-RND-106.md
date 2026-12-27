# REQ-RND-106: The glow of a lamp leaves the picture and comes into it without a jump

| Field | Value |
|---|---|
| ID | REQ-RND-106 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issues #1362, #1482, #1483, #1484, #1485, #1487 and #1522, tracker #1353 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

When a glowing body leaves the picture or comes into it, its glow in the picture SHALL go and come over a distance, and SHALL NOT appear or disappear at once.

## Rationale

Bloom takes its light from the picture. A lamp that passes the edge took its whole glow with it, within the few frames in which its last pixels left. In a street at night, parts of the picture beside the edge jumped by more than 100 of 255.

## Acceptance criteria

A jump is what the tool `vibe-benchmark stability` counts as one: the mean of a part of 24 × 24 pixels changes from one frame to the next by more than 2 of 255, and stands out four times from the frames around it. Beside the edge is up to 240 pixels from the left and right edge and 216 from the upper and lower one, at 1920 × 1080.

1. In a walk through the street of the tool and in a turn there, no part beside the edge jumps because of a lamp that goes out, at the default strength.
2. The same for a lamp that comes in.
3. The same for small and distant lamps in a slow turn of 3 degrees a second. Not met in 3 of 16 walks, which have a jump of 2.1 or 2.2. They are not from the border: without one, two of them are there too, and the third is there when the same walk is drawn wider and the edge is a line inside the picture. #1383 has them.
4. A body beside the picture glows as it does in the picture: not through a wall, not where its texture is dark or has holes, as weakly through fog, and by what the automatic exposure shows as white. A wall hides a lamp of a few pixels at slants up to 60 degrees to both sides, and takes nothing from a lamp that is on it. A body hides a small lamp behind it whether it glows or not, and goes on hiding it as it gets small. The same is so for a larger lamp, and for the far half of a long one. No lamp hides itself. When a wall uncovers such a lamp, no frame changes the light in the picture by more than the same lamp in the picture does, nor by a larger part of its own glow.
5. The width of the border is a setting, in percent of the height of the picture. At 0 nothing is drawn beside the picture. A lamp in the middle of the picture has the same glow with and without a border. An even bright place that goes on over the edge, such as the sky, a sunlit wall or a glowing wall in the sun, has the same glow within 3 %. The glow of a bright place that ends just inside the edge no longer piles up at the rim; the decision record has by how much the rim gets darker.
6. A scene sets the width. It survives saving and loading.
7. At 2560 × 1440 on an RTX 2080 SUPER, the default border adds to the time of bloom on the GPU at most:
   - 0.04 ms when nothing glows beside the edge;
   - 0.2 ms with 30 small lamps at one side;
   - 0.32 ms with 1,000 bodies there, one of them a lamp;
   - 0.65 ms with 1,000 small round lamps at three sides, of 384 triangles each, and 0.9 ms when 470 of them have another one before them;
   - 4 ms with 10,000 of them, and 7.5 ms when about 8,500 have another one before them, at the clock of 1650 MHz. The time grows with the lamps and their triangles and has no upper limit; the decision record has how.
8. The textures of the small picture of what is beside the picture are made in the first frame that has a light there, and not before. They stay until the size of the picture changes, and are then made again only when a light is there. The frame that makes them takes at most 4 ms longer than the next one, at 2560 × 1440 on an RTX 2080 SUPER.
9. While a lamp is handed over from the picture to the small picture beside it, it never glows more than 1 % above what it does at the same place without a border.
10. Under temporal smoothing, a slow lamp beside the picture has no stairs. At 0.1 pixels in a frame, no frame changes the glow of a round lamp by more than 2.5 %, that of an upright bar by more than 3.5 % and that of a level one by more than 3 %. About 1.5 % of that is the way of the lamp. A lamp that moves by 6 pixels in a frame along the edge keeps nine tenths of its glow, whether it is solid, transparent or a sprite.
11. A lamp above the largest light that bloom reads or that the picture can store glows beside the picture as it does in the picture.

## What is covered

Solid and masked bodies with an `emissive` material. [REQ-RND-111](REQ-RND-111.md) covers the disc of the sun, sprites and transparent bodies. The glow of bright reflections goes and comes at the edge as it did before this requirement.

## What this does not limit

The plain step of the glow of a near and bright lamp that moves by many pixels in a frame is a motion of the picture. It is measured and reported in the decision record, and has no limit.

## Verification

| Criterion | How |
|---|---|
| 1 to 3 | Measured with the tool in eight places of the street; the numbers are in the decision record. `req_rnd_106_*` in `crates/vibe-engine/tests/render_features/glow_at_the_edge.rs`, on the GPU, hold the change of the whole glow in one frame, at two edges, for two sizes of the picture and for small and large lamps. `glow_at_the_edge/thin.rs` holds it for thin bars, upright, level and slanted. `glow_at_the_edge/sides.rs` holds that no lamp is missed at a side of the picture |
| 4 | `req_rnd_106_a_lamp_behind_a_wall_*`, `*_only_the_parts_of_a_body_that_glow_*`, `*_fog_hides_a_lamp_*` and `*_the_exposure_decides_*` in `glow_at_the_edge/still.rs`; walls at both slants, a post and a lamp on a wall in `glow_at_the_edge/behind.rs`; small bodies that glow, before small and larger lamps, in `glow_at_the_edge/bodies.rs`; long lamps that run away from the camera in `glow_at_the_edge/long.rs`; and the unit tests `req_rnd_106_each_small_body_that_another_may_hide_is_found` and `req_rnd_106_no_point_of_a_body_hides_another_one_of_it` |
| 5 | `req_rnd_106_a_lamp_in_the_middle_*`, `*_bright_places_that_are_no_lamps_*`, `*_a_glowing_wall_in_the_sun_*`, `*_at_an_edge_of_0_*` and `*_the_edge_can_change_*` there, and the unit tests of the border in `crates/vibe-renderer/src/bloom/tests.rs` |
| 6 | The test of the described components in `crates/vibe-scene/src/registry/described.rs`, and `both_ways` in `crates/vibe-engine/tests` |
| 7 | `time_of_the_glow_beside_the_picture` in `glow_at_the_edge/cost.rs`, an ignored test that measures on a quiet machine. The limits are the measured times with a margin of 14 to 48 %. At 10,000 lamps they depend on the clock of the GPU, so look at the clock first when it fails |
| 8 | `req_rnd_106_the_small_picture_is_made_when_a_lamp_first_comes_near_the_edge` in `glow_at_the_edge/kept.rs`. `time_of_the_frame_with_the_first_lamp` there, an ignored test, measures that frame |
| 1 and 2, in other pictures | `glow_at_the_edge/cases.rs`: 1440 lines, a view of 15 degrees, and no smoothing over time |
| 9 and 10 | `glow_at_the_edge/even.rs`, and `glow_at_the_edge/thin.rs` for the bars |
| 11 | `glow_at_the_edge/limit.rs` |

## Notes

[ADR-0187](../../decisions/ADR-0187-glow-of-what-is-beside-the-picture.md) has the method, the ways that were tried, the costs and the limits. [ADR-0195](../../decisions/ADR-0195-glow-beside-the-picture-over-time.md) has the smoothing over time.
