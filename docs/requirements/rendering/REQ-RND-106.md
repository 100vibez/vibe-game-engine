# REQ-RND-106: The glow of a lamp leaves the picture and comes into it without a jump

| Field | Value |
|---|---|
| ID | REQ-RND-106 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1362, tracker #1353 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

When a glowing body leaves the picture or comes into it, its glow in the picture SHALL go and come over a distance, and SHALL NOT appear or disappear at once.

## Rationale

Bloom takes its light from the picture. A lamp that passes the edge took its whole glow with it, within the few frames in which its last pixels left. In a street at night, parts of the picture beside the edge jumped by more than 100 of 255.

## Acceptance criteria

A jump is what the tool `vibe-benchmark stability` counts as one: the mean of a part of 24 × 24 pixels changes from one frame to the next by more than 2 of 255, and stands out four times from the frames around it.

1. In a walk through the street of the tool and in a turn there, no part beside the edge jumps because of a lamp that goes out, at the default strength.
2. The same for a lamp that comes in.
3. The same for small and distant lamps in a slow turn of 3 degrees a second.
4. A body beside the picture glows as it does in the picture: not through a wall, not where its texture is dark or has holes, as weakly through fog, and by what the automatic exposure shows as white. A wall hides a lamp of a few pixels at slants up to 60 degrees to both sides, and takes nothing from a lamp that is on it. A body hides a small lamp behind it whether it glows or not, and goes on hiding it as it gets small. A small lamp does not hide itself. When a wall uncovers such a lamp, no frame changes the light in the picture by more than the same lamp in the picture does.
5. The width of the border is a setting, in percent of the height of the picture. At 0 nothing is drawn beside the picture. A lamp in the middle of the picture has the same glow with and without a border. An even bright place that goes on over the edge, such as the sky, a sunlit wall or a glowing wall in the sun, has the same glow within 3 %. The glow of a bright place that ends just inside the edge no longer piles up at the rim; the decision record has by how much the rim gets darker.
6. A scene sets the width. It survives saving and loading.
7. At 2560 × 1440 on an RTX 2080 SUPER, the default border adds to the time of bloom on the GPU at most:
   - 0.04 ms when nothing glows beside the edge;
   - 0.13 ms with 30 small lamps at one side;
   - 0.25 ms with 1,000 bodies there, one of them a lamp;
   - 0.5 ms with 1,000 small round lamps at three sides, of 384 triangles each, and 0.7 ms when about half of them have another one before them;
   - 3.5 and 6.5 ms with 10,000 of them, at the clock of 1650 MHz. The time grows with the lamps and their triangles and has no upper limit; the decision record has how.

## What is covered

Solid and masked bodies with an `emissive` material. The glow of the disc of the sun, of sprites, of transparent bodies and of bright reflections goes and comes at the edge as it did before this requirement. #1442 is to cover the first three.

## What this does not limit

The plain step of the glow of a near and bright lamp that moves by many pixels in a frame is a motion of the picture. It is measured and reported in the decision record, and has no limit.

## Verification

| Criterion | How |
|---|---|
| 1 to 3 | Measured with the tool in eight places of the street; the numbers are in the decision record. `req_rnd_106_*` in `crates/vibe-engine/tests/render_features/glow_at_the_edge.rs`, on the GPU, hold the change of the whole glow in one frame, at two edges, for two sizes of the picture and for small and large lamps. `glow_at_the_edge/thin.rs` holds it for thin bars, upright, level and slanted |
| 4 | `req_rnd_106_a_lamp_behind_a_wall_*`, `*_only_the_parts_of_a_body_that_glow_*`, `*_fog_hides_a_lamp_*` and `*_the_exposure_decides_*` in `glow_at_the_edge/still.rs`; walls at both slants, a post and a lamp on a wall in `glow_at_the_edge/behind.rs`; small bodies that glow, before a lamp, in `glow_at_the_edge/bodies.rs`; and the unit test `req_rnd_106_each_small_body_that_another_may_hide_is_found` |
| 5 | `req_rnd_106_a_lamp_in_the_middle_*`, `*_bright_places_that_are_no_lamps_*`, `*_a_glowing_wall_in_the_sun_*`, `*_at_an_edge_of_0_*` and `*_the_edge_can_change_*` there, and the unit tests of the border in `crates/vibe-renderer/src/bloom/tests.rs` |
| 6 | The test of the described components in `crates/vibe-scene/src/registry/described.rs`, and `both_ways` in `crates/vibe-engine/tests` |
| 7 | `time_of_the_glow_beside_the_picture` in `glow_at_the_edge/cost.rs`, an ignored test that measures on a quiet machine. The limits are the measured times with a margin of 10 to 48 %. At 10,000 lamps they depend on the clock of the GPU, so look at the clock first when it fails |

## Notes

[ADR-0187](../../decisions/ADR-0187-glow-of-what-is-beside-the-picture.md) has the method, the ways that were tried, the costs and the limits.
