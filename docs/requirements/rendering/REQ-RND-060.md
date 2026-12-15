# REQ-RND-060: Smooth surfaces inside a reflection probe's box mirror the room, in its colours and in its place

| Field | Value |
|---|---|
| ID | REQ-RND-060 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #763; `docs/decisions/ADR-0095-reflection-probes.md` |
| Crates | `vibe-renderer`, `vibe-scene`, `vibe-engine` |

## Requirement

A smooth surface inside the box of a `ReflectionProbe` SHALL mirror what the probe sees from the middle of its box, read in the direction in which the reflected ray meets the box, in place of the sky; and the reflections on the screen SHALL take away the colour that the surface added, not that of the sky.

## Rationale

Without probes, a smooth surface mirrors the sky, dimmed by the light probes (`light_around` in `surface/indirect_probes.wgsl`). In a closed room that is the wrong content: a polished floor shows the colour of the sky, and the bright horizon of the sky shows as white strips along the foot of the walls (the room of the demo, #827). The screen-space reflections cover only what is in the picture, and where they hit they take away the colour of the sky (`ssr_resolve.wgsl`), which next to a coloured wall is the wrong colour.

## Acceptance criteria

The room of the criteria is closed, 6 × 3 × 6 m inside, with walls that glow with a known light and have no colour of their own (albedo 0), a sky of the same light everywhere 4 times brighter than the brightest wall, no other light, screen-space reflections off unless named. A probe's box is the inside of the room, with a border of 0.5 m.

1. A floor of white metal with a roughness of 0.05 shows, at the pixels where it mirrors the middle of the red wall, of the green wall and of the blue ceiling, the light of that wall within 10 % in each channel (the reference: a mirror of white metal reflects what it sees, REQ-RND-019). Without the probe it shows the sky, more than twice as bright.
2. A smooth metal ball in the middle of the room shows red on the side of the red wall and green on the side of the green wall (one channel more than 3 times the other), and no pixel of it is as bright as half the sky.
3. A square mark that glows on a wall is mirrored in the floor where the reflection of the mark can be calculated to be, within 3 pixels at 480 × 270, seen from two places of the camera.
4. With screen-space reflections on, a floor of white metal with a roughness of 0.2 shows the red wall within 10 % in each channel, where the rays hit the wall: the resolve pass takes away the red that the surface added, not the white of the sky.
5. Outside every box, a surface mirrors what it did without probes.

## Verification

Tests in `crates/vibe-engine/tests/render_features/reflection_probes.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_060_a_mirror_floor_shows_the_walls_and_not_the_sky` |
| 2 | `req_rnd_060_a_metal_ball_shows_each_wall_on_its_side` |
| 3 | `req_rnd_060_a_mark_is_mirrored_where_it_is_calculated_to_be` |
| 4 | `req_rnd_060_screen_reflections_keep_the_colour_of_the_wall` |
| 5 | `req_rnd_060_outside_the_box_nothing_changes` |

## Notes

Parallax correction for a box (Lagarde and Zanuttini 2012) is exact for a mirror, for a point on the box. Objects inside the room are mirrored as if they stood on its walls; rough surfaces read blurred levels with the same direction.
