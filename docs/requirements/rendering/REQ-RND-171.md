# REQ-RND-171: A body darkens the light of the sky on what lies near it

| Field | Value |
|---|---|
| ID | REQ-RND-171 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Issue #1744, from a car that looked as if it floated over a wet road |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

A game SHALL be able to give a body that moves a simple shape by which it takes the even and the mirrored light of the sky from the surfaces near it, on every level of hardware, also where no camera sees the side of the body that a surface faces.

## Rationale

The road right under a car should be the darkest place around it. The picture does not show the underside of the car, so every effect that reads the picture leaves the road there as bright as the open road, or brighter where it is wet. The eye then takes the mirror image of the tail, which lies apart from the car, for its shadow, and the car floats.

## Acceptance criteria

1. An entity with `BodyShade` has a box of its own, given by its middle and half of its size in the space of the entity, that follows the entity. Several boxes are several entities below it. A scene file holds it.
2. A black box of 1.9 × 0.9 × 4.4 m, 0.25 m over a road of roughness 0.3 under an even sky, is seen from a height of 1.9 m and 3.4 m behind it. Of the light that the road has without the box, these parts are left behind the box, each within 0.05:

   | Behind the box, in metres | -0.3 | 0.05 | 0.3 | 0.7 | 1.1 | 1.6 |
   |---|---|---|---|---|---|---|
   | Even light | 0.14 | 0.54 | 0.66 | 0.81 | 0.89 | 0.95 |
   | Mirrored light | 0.01 | 0.01 | 0.02 | 0.05 | 0.23 | 0.87 |

3. Criterion 2 holds on every level, with the effects that read the picture off. While the body moves the road has the light that it has under the body at rest in the same place.
4. A scene in which nothing has a `BodyShade` gives the picture that it gave before, to one step of 255 at the most, and has no pass, texture or buffer more. The first one that comes in play makes no shader anew.
5. The effect of a box ends without a border that can be seen, and surfaces inside of the box keep their light.
6. The light of the sun and of lamps is not changed.
7. At least 16 boxes count in a frame. In a scene with more, those count that look largest from the camera, and none comes or goes with a step.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_171_the_box_follows_the_place_the_turn_and_the_scale_of_its_entity` and `req_rnd_171_a_box_without_a_size_or_a_place_is_none` in `crates/vibe-renderer/src/body_shade.rs`; the component goes both ways through a scene file in `crates/vibe-engine/tests/both_ways/mod.rs` |
| 2 | `req_rnd_171_a_road_has_the_light_that_a_body_over_it_leaves` in `crates/vibe-engine/tests/render_features/body_shade.rs` |
| 3 | `req_rnd_171_a_body_leaves_the_same_light_on_every_level` and `req_rnd_171_the_shade_follows_a_body_that_moves` beside it |
| 4 | `req_rnd_171_the_first_body_of_a_scene_makes_no_pipeline` in `crates/vibe-engine/src/render/state/shader_making/tests.rs`; nothing more is sent: `req_rnd_171_only_the_boxes_in_use_are_sent` in `crates/vibe-renderer/src/light_uniform.rs` and `vibe-benchmark counts --check tools/benchmark/counts.json`, whose file stays as it was; the pictures of `scripts/same_pictures.sh`, not compared yet |
| 5 | `req_rnd_171_the_shade_of_a_body_ends_without_a_border` and `req_rnd_171_what_lies_inside_of_the_box_keeps_its_light` in `crates/vibe-engine/tests/render_features/body_shade.rs` |
| 6 | `req_rnd_171_the_light_of_the_sun_and_of_lamps_stays` beside them |
| 7 | `req_rnd_171_the_shader_has_room_for_as_many_boxes` and `req_rnd_171_the_boxes_that_look_largest_count_and_the_last_ones_fade` in `crates/vibe-renderer/src/body_shade.rs` |

The values of criterion 2 were counted with 30,000 rays or more for each place, outside of the engine.
