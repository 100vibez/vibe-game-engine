# REQ-RND-051: A camera keeps pixel art sharp

| Field | Value |
|---|---|
| ID | REQ-RND-051 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #656; ADR-0014, decision 3a; ADR-0043 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A camera without perspective that has the component `PixelArtView` SHALL draw each pixel of the art as a square of a whole number of pixels of the screen, at every size of the window, and SHALL move over the world in whole pixels of the art.

## Rationale

A window is rarely a whole multiple of what a camera shows. With a view of 180 pixels of the art in a window 800 pixels high, a pixel of the art is 4.44 pixels of the screen: some are 4 wide and others 5, and which ones changes when the camera moves. Pixel art then flickers and looks uneven.

## Acceptance criteria

"The art" is every sprite whose `pixels_per_unit` is that of the camera, read with the filter `nearest`, and that is not turned, or turned by quarters, and scaled by whole numbers.

1. Each pixel of the art is a square of N by N pixels of the screen with the bytes of its file, at even and odd widths and heights of the window, also when the camera and the sprites are at parts of a pixel.
2. N is the largest whole number with which the view still shows the height that the camera asks for, and at least 1. A height that fits exactly is drawn as it is.
3. The camera is drawn at the whole pixel of the art nearest to its place in the world, along its own right and up. A camera on a body is drawn at the one nearest to the place of the body between two steps. Its depth, its `Transform` and the height in its `Camera` stay.
4. The edges of the art are on the edges of these pixels, wherever the anchor is and also when the sprite is mirrored.
5. A sprite or a text in the world that moves together with the camera, at a distance of whole pixels of the art or none, stays on the same pixels of the screen. So does a sprite that is turned or scaled in any way.
6. A sprite that is turned or scaled in another way than the art keeps its turn, its size and its anchor exactly.
7. With perspective the picture is that of the camera without the component, and the log says so once.
8. The same holds for a `pixels_per_unit` that is not a finite number above 0.
9. `CameraView` tells the view that is drawn: the ray through the middle of any pixel of the screen meets the pixel of the art that is seen there.
10. Temporal smoothing takes the view that is drawn as the view of the frame before. A camera that moves inside a pixel of the art leaves no trace in the picture.
11. `OutputSettings::scale` does not change what the view shows. At 2 the picture is the same as at 1.
12. Nothing changes for a camera without the component, and for the camera that a program gives to `SceneRenderer`, as the viewport of the editor does.
13. The component can be in a scene file, and can be added in the Inspector of the editor. A field that is left out has its default.

## Verification

In `crates/vibe-engine/src/render/extraction/pixel_art/tests.rs` ("unit") without a GPU, and in `crates/vibe-engine/tests/render_features/pixel_art.rs` ("picture") with one.

| Criterion | How |
|---|---|
| 1 | Picture: `req_rnd_051_each_pixel_of_the_art_is_a_square_with_the_bytes_of_its_file` compares every byte at eight sizes and five places of the camera. Unit: `req_rnd_051_an_odd_side_moves_the_view_by_half_a_pixel_of_the_screen` |
| 2 | Unit: `req_rnd_051_the_view_shows_what_is_asked_for_with_the_largest_whole_pixels` and `req_rnd_051_a_height_that_fits_exactly_is_drawn_as_it_is`; the picture test of criterion 1 |
| 3 | Unit: `req_rnd_051_the_camera_is_drawn_at_whole_pixels_of_the_art` and `req_rnd_051_a_turned_camera_moves_along_its_own_sides`. `req_rnd_051_a_camera_on_a_body_is_drawn_at_the_whole_pixel_nearest_to_the_body` in `between_steps/tests/cases.rs` |
| 4 | Unit: `req_rnd_051_the_edges_of_a_sprite_are_on_the_grid` and `req_rnd_051_a_mirrored_sprite_covers_the_same_pixels` |
| 5 | Picture: `req_rnd_051_what_moves_with_the_camera_stays_on_the_same_pixels_of_the_screen`. Unit: `req_rnd_051_a_text_is_put_on_the_grid_only_for_such_a_camera` |
| 6 | Unit: `req_rnd_051_a_sprite_that_turns_or_grows_is_exact_around_its_anchor` |
| 7 | Picture: `req_rnd_051_with_perspective_the_picture_is_that_of_the_camera_alone`. Unit: `req_rnd_051_a_camera_that_cannot_do_it_is_drawn_as_without_and_the_log_says_it_once` |
| 8 | The same unit test |
| 9 | Picture: `req_rnd_051_a_click_finds_the_pixel_of_the_art_under_it` asks for every pixel of the screen |
| 10 | Picture: `req_rnd_051_frames_are_mixed_over_the_view_that_is_drawn` |
| 11 | Picture: `req_rnd_051_the_view_is_the_same_at_every_scale_of_the_output` |
| 12 | Picture: `req_rnd_051_a_camera_of_the_caller_is_drawn_exactly_where_it_is`. For other scenes, the counts of `tools/benchmark/counts.json` and the picture tests of the other requirements |
| 13 | `req_scene_006_the_built_in_names_spawn_with_no_registration` in `crates/vibe-scene/tests/spawner_registry.rs` and `req_editor_067_every_added_component_is_read_by_a_game` in `crates/vibe-editor/tests/inspector_components.rs`. The camera of the picture tests comes from a scene |

## Notes

A height of the camera that cannot be used (REQ-RND-039) is drawn as 10 units, without whole pixels. The log names the height.

A small picture that is scaled, in which turned sprites have whole pixels too, is issue #629.
