# REQ-RND-044: A sprite shows a picture, or a part of one, at the place of its entity

| Field | Value |
|---|---|
| ID | REQ-RND-044 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, capability "Sprites"; issue #655; ADR-0038 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-assets`, `vibe-editor` |

## Requirement

An entity with the component `Sprite` SHALL show a picture, or a rectangle of one, at the place, the turn and the scale of the entity, with the colours and the transparency of the picture.

## Rationale

A 2D game is made of pictures. Until now a game had to put a picture on a thin cube with a glowing material. The picture then had the size of the cube and not its own, a part of a sheet could not be chosen, and dark edges showed where the picture is transparent.

## Acceptance criteria

1. In a frame without a tone curve, each pixel of the picture is seen with the colour that the file has, whatever lights are in the scene, with and without perspective.
2. A pixel of the picture covers one unit of the world divided by `pixels_per_unit`, which is 100 if nothing is said. The point that `anchor` names is at the place of the entity. The sprite turns, grows and is mirrored around it.
3. Without a rotation the sprite is read from +Z. It is seen from both sides. With `visible` off it is not drawn.
4. What is behind a sprite is seen through it by the transparency of the picture times that of the colour. The colours that the picture has below transparent pixels do not show at its edges, also when it is drawn larger or smaller than it is.
5. With a `rect`, only that part is seen, and nothing of what is beside it: with both filters, with smaller versions, enlarged, made small and turned. The part can be another in every frame.
6. A sprite whose picture is not loaded yet is not drawn. Nor is one without a picture whose `SpriteAnimation` names a sheet that is not loaded yet. Any other sprite without a picture, and one whose picture failed, shows white in its colour: in the size of its `rect`, or one pixel large.
7. A sprite with a number that means nothing is not drawn, and the log says it once: `pixels_per_unit` that is not a finite number above 0, a `rect` without a width or a height, and an `anchor`, a colour or a transform that is not finite. Where a `rect` reaches out of the picture, the pixels at the edge go on. Nothing panics, and other sprites are drawn.
8. A scene file can have the component under the name `Sprite`, with defaults for the fields that are left out. Its picture is loaded, put into a pack, and found by the question which scene uses a file. The editor can add the component and shows its fields.

## Verification

Tests of pictures are in `crates/vibe-engine/tests/render_features/sprites/`.

| Criterion | How |
|---|---|
| 1 | `req_rnd_044_a_sprite_has_the_size_and_the_colours_of_its_picture`, and `req_rnd_044_in_the_frame_of_a_2d_game_a_sprite_has_the_bytes_of_its_file` |
| 2 | The same, `req_rnd_044_the_anchor_is_at_the_entity_and_the_sprite_follows_it`, and the tests of the rows in `crates/vibe-renderer/src/sprite/tests.rs` |
| 3 | `req_rnd_044_a_sprite_is_seen_from_both_sides_and_only_when_it_is_visible` |
| 4 | `req_rnd_044_the_transparency_of_the_picture_and_of_the_colour_are_multiplied`, `req_rnd_044_what_is_below_transparent_pixels_does_not_show_at_an_edge`, and `req_rnd_044_what_is_below_transparent_pixels_adds_no_colour` in `crates/vibe-assets/src/gpu_texture/mipmaps.rs` |
| 5 | `req_rnd_044_a_part_of_a_picture_shows_nothing_beside_it`, `req_rnd_044_a_cell_on_a_grid_is_read_from_the_smaller_versions` and `req_rnd_044_the_part_can_change_every_frame` |
| 6 | `req_rnd_044_without_its_picture_a_sprite_shows_its_colour`, and the tests in `crates/vibe-engine/src/render/state/sprites/tests.rs` |
| 7 | `req_rnd_044_a_sprite_with_a_wrong_number_is_not_drawn_and_the_others_are`, `req_rnd_044_outside_the_picture_its_edge_goes_on`, and the tests of the rows. The lines in the log are read in the code |
| 8 | The tests in `crates/vibe-engine/tests/sprite_scene.rs`, `req_scene_006_the_built_in_names_spawn_with_no_registration` in `crates/vibe-scene/tests/spawner_registry.rs`, `every_built_in_component_and_setting_is_described` in `crates/vibe-scene/src/registry/described.rs`, and `req_editor_067_every_added_component_is_read_by_a_game` in the editor |

## Notes

How to use sprites, the settings for pixel art and what to know about sheets are in [Sprites](../../rendering/sprites.md). The order of sprites and their cost are [REQ-RND-045](REQ-RND-045.md). Lists of cells and pictures that change by themselves are issue #657.

A texture that is compressed in blocks can change colours by a few steps. Criterion 1 is for a picture with `"compression": "none"`, as pixel art needs.
