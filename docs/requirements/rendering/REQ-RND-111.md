# REQ-RND-111: The glow of sprites, transparent bodies and the sun leaves the picture without a jump

| Field | Value |
|---|---|
| ID | REQ-RND-111 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1442, tracker #1353 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

When a sprite, a block of tiles, a transparent body or the disc of the sun leaves the picture or comes into it, its glow in the picture SHALL go and come over a distance, and SHALL NOT appear or disappear at once.

## Rationale

[REQ-RND-106](REQ-RND-106.md) has this for solid bodies. A flame, a spark, a lit sign and a glass lamp are sprites or transparent bodies, and jumped by more than 100 of 255 at the edge.

## Acceptance criteria

A jump is counted as in REQ-RND-106.

1. In a slow turn of 3 degrees a second, no part of the picture jumps by more than 2 of 255 because a transparent body or the sun goes out or comes in. A square sprite jumps by at most 4: its sides fade in stairs, as those of a solid square do, and #1522 has that. Thin sprites that are brighter than white only together count as one light. Beside the picture, a transparent body glows as a solid one that sends out as much light, within 2 %.
2. In every frame in which such a light moves by a pixel, or by two for the sun, at most 12 % of its glow goes or comes, and 8 % for the sun.
3. What is before a light hides the same part of it beside the picture as in the picture, within 3 % of its glow: a solid wall, a wall sprite, and a sprite or a transparent body that lets half of the light through. What is behind a light takes nothing from it, also when the light is a few pixels wide.
4. With `edge` at 0, nothing of this is drawn.
5. At 2560 × 1440 on an RTX 2080 SUPER, the default border adds to the time of bloom on the GPU at most:
   - 0.35 ms with 1,000 small bright sprites, and with 1,000 dark ones beside 30 lamps;
   - 0.4 ms with 30 lamps behind a transparent body over the whole picture;
   - 0.08 ms with the sun.

## What is not covered

Texts in the world, bright reflections, and the colour that thin glass gives to a lamp behind it. The decision record has them.

## Verification

| Criterion | How |
|---|---|
| 1 | Measured with the tool `vibe-benchmark stability` from four starting places; the numbers are in the decision record. `req_rnd_111_a_transparent_body_glows_as_a_solid_one_does` in `crates/vibe-engine/tests/render_features/glow_at_the_edge/through.rs` |
| 2 | `req_rnd_111_a_sprite_*`, `*_thin_sprites_*`, `*_a_transparent_body_goes_*` and `*_a_layer_of_tiles_*` in `glow_at_the_edge/through.rs`, and `*_the_sun_goes_*` in `glow_at_the_edge/sun.rs` |
| 3 | `req_rnd_111_what_is_before_a_lamp_*`, `*_a_transparent_body_hides_*` and `*_what_is_behind_a_lamp_*` in `glow_at_the_edge/through.rs`, and `*_a_wall_hides_the_sun_*` in `glow_at_the_edge/sun.rs` |
| 4 | `req_rnd_106_*_at_an_edge_of_0_*` in `glow_at_the_edge/still.rs` |
| 5 | `time_of_the_glow_of_what_is_seen_through_beside_the_picture` in `glow_at_the_edge/cost.rs`, an ignored test that measures on a quiet machine. The limits are the measured times with a margin of 35 to 70 % |

The unit tests `req_rnd_111_*` in `crates/vibe-renderer/src/sprite/balls.rs` hold that no part of a sprite or of a block of tiles is outside the ball by which it is chosen.

## Notes

[ADR-0193](../../decisions/ADR-0193-glow-of-what-is-seen-through-beside-the-picture.md) has the method, the numbers and the limits.
