# REQ-RND-068: A sprite can turn to face the camera in a 3D scene

| Field | Value |
|---|---|
| ID | REQ-RND-068 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | ADR-0014, example 6 and the list "Later"; issue #799; ADR-0106 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A sprite whose `facing` is `Camera` SHALL be drawn in a plane of the view, upright on the screen, and one whose `facing` is `CameraUpright` SHALL turn around the Y axis through its anchor to the camera and stay upright in the world. Both SHALL keep the depth, the order and the motion of other sprites (REQ-RND-045), and SHALL send nothing to the GPU when only the camera moves.

## Rationale

A 3D scene with flat pictures in it has characters that always face the camera, trees as pictures in a forest, and grass and particles seen from every side (ADR-0014, example 6). Until now a game had to turn each such entity to the camera in every frame itself. Each turned sprite was then a changed row, and was sent to the GPU whenever the camera turned.

## Acceptance criteria

1. With `Camera`, a sprite is seen from every side, from above and from below as from the front, with and without perspective. The rotation of its entity does not matter; its place and its scale do.
2. With `CameraUpright`, the up of the sprite stays +Y of the world: seen from the side at its height it is seen as from the front, and seen from above it still stands up in the world, turned around Y to the camera, and looks shorter.
3. The anchor of a sprite that faces the camera stays at the place of its entity, and the sprite turns around it. `mirror_x`, `mirror_y`, `pixels_per_unit`, `rect` and `color` act as for any sprite.
4. A solid object in front of a sprite that faces the camera hides it. Of two such sprites, the nearer one along the view is in front.
5. While only the camera moves or turns, nothing of a sprite that faces the camera is sent: its row stays the same. With temporal anti-aliasing, it leaves no trail while the camera turns around it.
6. A sprite whose `facing` is `Entity`, the default, is drawn as before: the pictures of the tests of sprites, tile layers and pixel art are the same, byte for byte, and a row has 72 bytes.
7. With `PixelArtView`, a sprite that faces the camera is put on the grid of the art as one that is not turned: its pixels are whole pixels of the screen, also when the camera of the view is turned.
8. A scene file can have the field `facing`, with `Entity` if it is left out. The editor's Inspector offers its three values, and a click in the viewport hits a sprite that faces the camera where the viewport draws it.

## Verification

Tests of pictures are in `crates/vibe-engine/tests/render_features/sprites/`, on the GPU of the machine.

| Criterion | How |
|---|---|
| 1 | `req_rnd_068_a_sprite_that_faces_the_camera_is_seen_from_every_side_as_from_the_front` in `facing.rs` |
| 2 | `req_rnd_068_an_upright_sprite_turns_around_y_and_stays_upright` in `facing.rs` |
| 3 | `req_rnd_068_a_sprite_that_faces_the_camera_is_seen_from_every_side_as_from_the_front` (anchor, mirror, scale), and `req_rnd_068_a_facing_row_keeps_its_sides_in_the_plane_it_faces` in `crates/vibe-renderer/src/sprite/tests.rs` |
| 4 | `req_rnd_068_a_sprite_that_faces_the_camera_keeps_its_depth` in `facing.rs` |
| 5 | `req_rnd_068_a_sprite_that_faces_the_camera_sends_nothing_while_the_camera_moves` in `facing.rs`, and `req_rnd_068_a_sprite_that_faces_the_camera_leaves_no_trail` in `motion.rs` |
| 6 | Inspection: the pictures that `render_features` writes before and after the change are compared byte by byte. `req_rnd_045_a_row_is_small` |
| 7 | `req_rnd_068_a_sprite_that_faces_the_camera_is_on_the_grid_of_the_art` in `crates/vibe-engine/tests/render_features/pixel_art.rs` |
| 8 | `req_rnd_044_a_scene_file_gives_the_sprite_back` in `crates/vibe-engine/tests/sprite_scene.rs`, `every_built_in_component_and_setting_is_described` in `crates/vibe-scene/src/registry/described.rs`, and `req_rnd_068_a_sprite_that_faces_the_camera_is_hit_where_it_is_drawn` in `crates/vibe-editor/src/shapes/sprite.rs` |

## Notes

The shader turns the sprite, with the axes of the camera of the frame; the row keeps the sides of the sprite in the plane it faces (ADR-0106). The cost of 10,000 trees is measured by `time_of_facing_trees` in `facing_cost.rs`; ADR-0106 has the numbers.

Both facings lie in a plane of the view, as `TextFacing::Camera` of a text in the world does, and do not point at the place of the camera. When the camera turns, the order of sprites at other depths changes, and their rows are sent for that reason (REQ-RND-045).

How to use it is in [Sprites](../../rendering/sprites.md#sprites-that-face-the-camera).
