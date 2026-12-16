# REQ-RND-064: A view of a fixed size in pixels is shown by a whole factor

| Field | Value |
|---|---|
| ID | REQ-RND-064 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #629; ADR-0014, decision 3b; ADR-0077 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A frame with `Smoothing::FixedView` SHALL draw its picture at the width and the height in pixels of the fixed view, whatever the size of the window, and SHALL show it in the middle of the window with each of its pixels a square of the same whole number of pixels of the window, with a border around it.

## Rationale

With a camera that fits whole pixels (REQ-RND-051), the pixels of the art are squares only while sprites are not turned or scaled by a part. A game in pixel art also wants a sprite that turns to keep pixels of the size of the others, and the same view in every window. Before this, the render size was only a part of the window (`OutputSettings::scale`), and the step to the window filtered linearly (`pass/scale_pass.rs`).

## Acceptance criteria

1. The picture is drawn at the size of the fixed view in every window, and the camera draws its view for that size. A width or a height of 0, and an `output.scale` other than 1, are refused by `RenderConfig::validate`, which names the setting. The frame has one pass more than without the fixed view, and none when the window has the size of the view.
2. In a window at least as large as the view, each pixel of the view is a square of N × N pixels of the window with its exact bytes, also where a sprite is turned. N is the largest whole number with which the view fits in the window.
3. The view is in the middle of the window, at whole pixels. Where the rest of a side is odd, the extra pixel is on the right or at the bottom. The rest of the window has the colour of the border, as stored in a picture file, and black when it is not set.
4. A camera with `PixelArtView` fits its view to the fixed view, not to the window.
5. A window that is smaller than the view in one direction shows the whole view, made smaller by the largest factor with which it fits, with a linear filter, in the middle and with the border beside it.
6. `CameraView` takes and gives points of the window: the ray through the middle of each pixel of the window meets the pixel of the art that is seen there, and `corner` and `size` tell where the view is in the window.
7. Texts on the screen and menus are drawn at the size of the window, over the view and the border, as without the fixed view. A menu that a game lays out in the pixels of the view is drawn with the view instead ([REQ-UI-008](../ui/REQ-UI-008.md)).
8. Without the fixed view nothing changes: the frames of 3D scenes have the same passes and the same counts.

## Verification

Unit tests without a GPU in `crates/vibe-renderer` ("unit"), and pictures in `crates/vibe-engine/tests/render_features/fixed_view.rs` ("picture").

| Criterion | How |
|---|---|
| 1 | Unit: `req_rnd_064_a_fixed_view_is_drawn_at_its_own_size_and_needs_one` in `pipeline_config.rs`, `req_rnd_064_a_fixed_view_adds_one_pass_that_shows_it_with_the_nearest_pixel` in `pipeline_builder/post.rs`. Picture: the test of criterion 2, whose view is the same in every window |
| 2 | Picture: `req_rnd_064_each_pixel_of_the_view_is_a_square_of_whole_pixels_with_a_border` compares every byte in seven windows with the picture at the size of the view. Unit: `req_rnd_064_the_factor_is_the_largest_whole_number_that_fits` in `fixed_view/tests.rs`, for every width from 320 to 1599 |
| 3 | Unit: `req_rnd_064_the_picture_is_in_the_middle_at_whole_pixels` and `req_rnd_064_the_border_is_black_unless_it_is_set` in `fixed_view/tests.rs`. Picture: the test of criterion 2, and `req_rnd_064_a_border_that_is_not_set_is_black` |
| 4 | Picture: `req_rnd_064_a_pixel_art_camera_fits_the_view_and_not_the_window` |
| 5 | Unit: `req_rnd_064_a_smaller_window_shows_the_whole_picture_made_smaller` in `fixed_view/tests.rs`. Picture: `req_rnd_064_a_smaller_window_shows_the_whole_view_made_smaller` finds the four corners of the view and the border |
| 6 | Picture: `req_rnd_064_a_click_finds_the_pixel_of_the_art_under_it` asks for every pixel of seven windows. Unit: `req_rnd_064_a_picture_shown_by_a_factor_maps_points_of_the_window` in `camera_view/tests.rs` |
| 7 | Picture: `req_rnd_064_texts_and_menus_are_drawn_at_the_size_of_the_window`: with the border in the colour of the background, the picture with a text and a menu is the same with and without the fixed view |
| 8 | The counts of `tools/benchmark/counts.json`, and `forward_plus_builder_compiles_minimal_graph` and the other tests of the passes in `crates/vibe-renderer/src/pipeline_builder.rs` |

## Notes

The design, and the choices that it leaves to the maintainer, are in [ADR-0077](../../decisions/ADR-0077-fixed-view.md). The example `examples/sprite-game` draws with a fixed view of 320 × 180 pixels; `the_view_is_the_same_in_every_window` in its `tests/play.rs` checks what its camera sees.

The render settings of a project (REQ-RND-052) cannot choose a fixed view yet. A game on a project with a file `Rendering.json` draws with the smoothing of that file instead.
