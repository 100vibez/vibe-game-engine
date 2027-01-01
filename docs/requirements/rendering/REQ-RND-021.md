# REQ-RND-021: Temporal anti-aliasing is smooth in motion

| Field | Value |
|---|---|
| ID | REQ-RND-021 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Finding #46, `devlog/research/engine-review-2026-12-02.md`; `docs/decisions/ADR-0006-light-and-frame.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

Temporal anti-aliasing SHALL smooth the edges of still and of moving things, and moving things SHALL leave no trail.

## Rationale

The first version worked on the finished picture, where very bright samples have already been cut off, and knew only how the camera moved. Objects that moved by themselves had hard edges or left a trail.

## Acceptance criteria

1. In a scene with edges in view, a still picture is closer to one with 16 samples for each pixel than half the difference without anti-aliasing. The pictures are compared in light, before tone mapping. The samples are weighted as temporal anti-aliasing weighs them: by their distance from the middle of the pixel, and less when they are very bright.
2. A still picture does not change from frame to frame.
3. While an object moves by two pixels in each frame, its edges are smooth, it is less than a quarter of a pixel off, and it is less than one pixel wider.
4. The same is true while the camera moves.
5. It works on light before bloom and tone mapping.
6. After a pause, such as a change of the settings, no old picture is mixed in.
7. Criteria 1 to 3 hold for a camera without perspective too, at every distance: the samples of a frame are moved by the same part of a pixel at every depth.
8. A line of three pixels that is 100 times brighter than white, on black, keeps its light and is not wider while the camera moves by 0.1 to 2.4 pixels in each frame: over 16 frames its light, squeezed as temporal anti-aliasing mixes it, is within 8 % of the light at rest, it is white for three pixels, within half a pixel, and no pixel is more than 2 % brighter than the line.
9. Bright wires of about half a pixel over dark ground flicker little while nothing moves: at their edges, a pixel changes by less than 1.2 of 255 from one frame to the next, as the mean over one round of the sample places.
10. Changed light reaches the same wires. When the sun falls to a tenth or rises to ten times its strength at once, the mean distance of their pixels to the settled picture is below 38 of 255 after 4 frames and below 4 after 64. After 128 frames the change is over: the mean of a round is within 1 of 255 of the settled picture, and 95 of 100 of these pixels are within 3.
11. Light that blinks goes on blinking, also when its period fits to a round of the samples. When a wide area or a line one pixel wide is on for half of every 2, 4, 8, 16, 16.5, 17 or 32 frames, at most 8 % of its light is left in the dark frames, and a wide area shows at least 90 % in the others. When a wide area is on for only one frame of 8 or 16, or dark for only one of 16 or 17, those frames show at least 80 % of the change on average.
12. A project can turn the memory of criterion 9 off, and so can a scene, whose word counts more than the project's. The memory is on by default. When it is turned off in a running picture, what is held fades over 32 frames, and after them a still pixel remembers nothing. A scene that says nothing leaves it to the project.
13. Thin things do not change at once by themselves. What a still pixel holds of them grows in equal steps over at least 12 frames. A sample place that begins to miss a thing, as in a very slow drift, does not end the memory of the others.
14. The picture does not depend on the unit of the light. With 4,096 times the light and an exposure of -12 stops, each pixel is within 1 % of the same picture with an exposure of 0.

## Verification

Picture tests are in `crates/vibe-engine/tests/render_features/temporal.rs`.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_021_a_still_picture_is_close_to_16_samples` in `tools/reference/src/still.rs`, with HDR-FLIP in five scenes; `the_falloff_is_that_of_the_shader` keeps the weights of the reference equal to those of TAA |
| 1, not too soft | `taa_is_close_to_many_samples_for_each_pixel`: the same limit against a plain average after tone mapping, at the edges of one bar |
| 1, for flat surfaces | `req_rnd_021_the_light_of_a_surface_stays_what_it_is` in `crates/vibe-renderer/src/pass/temporal_pass/tests.rs`: the light of a surface without edges is the same, bit by bit, after TAA |
| 2 | `taa_softens_edges_and_settles` |
| 3 | `taa_smooths_objects_that_move_and_leaves_no_trail` |
| 4 | `taa_smooths_while_the_camera_moves` |
| 3, for holes | `what_is_seen_through_a_moving_hole_does_not_smear` in `changes.rs` |
| 5 | `req_rnd_021_taa_mixes_light_before_bloom_and_tone_mapping`: at the edge of a bar with a light of 20 are values between 1.5 and 18, which only light that is not yet tone mapped can have, and the passes run in this order |
| 6 | `req_rnd_021_no_old_picture_is_mixed_in_after_a_pause`: the first frame after a pause is equal, bit by bit, to the first frame of a new renderer |
| 6, for the memory of thin things | `req_rnd_021_motion_a_pause_and_a_new_size_empty_the_memory` in `memory.rs` |
| 7 | `req_rnd_021_the_offset_is_the_same_part_of_a_pixel_at_every_depth` in `crates/vibe-renderer/src/taa/jitter.rs`, `req_rnd_021_a_still_picture_without_perspective_is_smooth_at_every_distance` (from 7 and from 300 units away) and `req_rnd_021_an_object_that_moves_without_perspective_leaves_no_trail`. `req_rnd_021_a_perspective_projection_is_the_same_in_every_bit` shows that the pictures with perspective do not change |
| 8 | `req_rnd_021_a_thin_bright_line_keeps_its_width_in_motion` |
| 9 | `req_rnd_021_wires_thinner_than_a_pixel_flicker_little` in `thin_edges.rs`. `req_rnd_021_a_still_pixel_remembers_which_places_miss_a_thing`, `…_remembers_a_dark_thing_too` and `…_a_thing_that_half_of_the_samples_hit_is_calm` in `crates/vibe-renderer/src/pass/temporal_pass/tests/memory.rs` show that the memory in the history comes back bit by bit |
| 9, for what is not a thin thing | `req_rnd_021_the_middle_of_a_small_lamp_stays_calm` in `thin_edges.rs`: the middle of a still lamp of about a pixel changes by less than 0.8 of 255 from frame to frame, on the mean. `req_rnd_021_light_above_white_and_faint_differences_are_not_held` in `memory.rs` |
| 10 | `req_rnd_021_changed_light_reaches_wires_thinner_than_a_pixel` in `thin_edges.rs`, from three places in a round. `req_rnd_021_a_thing_that_goes_out_is_gone_with_the_first_place_that_saw_it` in `memory.rs`, from all 16 places |
| 11 | `req_rnd_021_light_that_blinks_goes_on_blinking` in `memory.rs` |
| 12 | `req_rnd_021_thin_things_fade_when_they_are_let_go` in `held.rs`, beside `memory.rs`. `req_rnd_021_keeping_thin_things_needs_temporal_smoothing` in `crates/vibe-editor/tests/project_settings.rs`: the editor says where the choice does nothing. `req_rnd_021_without_the_memory_nothing_is_held` and `req_rnd_021_without_the_memory_no_flash_is_lost` in `memory.rs`, `req_rnd_021_an_edit_changes_and_removes_the_smoothing_of_a_running_game` in `crates/vibe-engine/src/scene_settings/tests.rs`, `req_rnd_021_a_scene_or_a_project_can_let_go_of_thin_things` in `thin_edges.rs`, `req_rnd_021_a_project_can_let_go_of_thin_things` in `crates/vibe-renderer/src/render_choices/tests.rs`, `req_rnd_021_keeping_thin_things_is_a_setting_of_the_scene` in `crates/vibe-editor/tests/environment/bounced_light.rs`. The tests of [REQ-SCENE-025](../scene/REQ-SCENE-025.md) go through every setting of a scene, this one too |
| 13 | `req_rnd_021_a_thin_thing_does_not_become_bright_at_once` and `req_rnd_021_one_place_that_changes_does_not_end_the_memory` in `held.rs` |
| 14 | `req_rnd_021_the_picture_does_not_depend_on_the_unit_of_the_light` in `crates/vibe-renderer/src/pass/temporal_pass/tests/exposed.rs` |
| 9 to 13, the rules of the memory | `req_rnd_021_the_first_frames_after_a_cut_prove_nothing` and `req_rnd_021_the_memory_does_not_change_the_light` in `held.rs`, `req_rnd_021_with_marks_at_more_than_14_places_nothing_is_held` in `memory.rs`, and without a GPU `req_rnd_021_the_passes_get_the_place_that_the_camera_samples` in `crates/vibe-engine/src/render/state/sample.rs` |

## Notes

Criterion 7 was added for 2D games ([ADR-0014](../../decisions/ADR-0014-2d-games.md), rule 1; issue #638). Before it, the offset of the samples was multiplied by the depth without perspective, and what was far away jumped by many pixels from frame to frame.

Criterion 8 was added with issue #1297. Before it, the history was mixed between pixels as light and squeezed after that, so half of a very bright pixel counted as almost all of it, and the line had 24 to 34 % too much light in motion. The sharp filter also went past the brightest value beside the line, and single pixels got a light of 10,000. At rest, the same mixing let a little light of a bright pixel into the ones beside it, because the place that is read is off by the rounding of 32-bit floats. That is less now, so a settled picture is slightly darker beside very bright edges.

Criteria 9 to 11 were added with issue #1398 ([ADR-0186](../../decisions/ADR-0186-thin-things-under-temporal-smoothing.md)). Criterion 2 looks at edges of things that are wider than a pixel, and did not notice the flicker of thinner ones. In the scene of the test, their pixels changed by 2.39 of 255 per frame before, and by 0.72 now, as the mean over all pixels at the wires.

Criteria 9 and 10 pull against each other, and the change is a trade. A thin edge follows changed light more slowly for the first frames, and faster after that. When the sun falls to a tenth, it is 34.1 of 255 away from the settled picture after 4 frames, where it was 27.5 before. After 8 frames it is 25.0 (21.6 before), after 16 it is 15.0 (16.6), after 32 it is 6.8 (11.4), and after 64 it is 2.8 (5.7). These are means over eight starting places; the worst of them is at most 1.5 higher.

Criterion 11 guards against the fault of the first forms of that change: they took a light that repeats with the sample places for a thing that the samples miss. The order of the places changes from round to round since then. What is left are flashes and dark frames of one single frame: the second of two can be lost if it meets the same place. The decision record says when.

Transparent objects have no motion of their own. They are mixed with the motion of what is behind them.

Criterion 14 was added with issue #1655. Before it, the samples were squeezed as if white were near 1. In a scene in real units, with a sun of 25,000 lux, all of them were squeezed to nearly 1, and a pixel between a dark and a bright thing became dark: black lines around everything. The factor of the automatic exposure is not counted, only the exposure of the output: a scene in real units that leaves everything to the automatic exposure still has too dark edges.

Flicker of fine details in a moving picture is not part of it, because it cannot be measured yet (REQ-RND-019, criterion 9).

Pull request #295 keeps the history in 32-bit floats and reprojects in 64 bits; pull request #303 widens the weights of the samples, so that TAA flickers less in motion.

Until 2026-12-13, criterion 1 did not say how the 16 samples are averaged, and was measured against a plain average of each pixel. Against that, the error of TAA is 0.47 to 0.71 of the one without anti-aliasing in the scenes with edges. The rest is the softness that #303 chose, because it flickers less in motion. The maintainer decided to keep the softness and to name the weights in the criterion. With them the error is 0.17 to 0.22.

This reference moves with the weights of TAA, so criterion 1 alone would not notice weights that are too soft. The second test of criterion 1 does, in one scene.

`occlusion-thin` is not a scene of the test: its bars have the colour of the wall behind them, so it has no edges in view. The numbers are in `devlog/research/plan-still-anti-aliasing.md`.

Criterion 13, the last sentence of criterion 10 and the fade of criterion 12 were added with issue #1478 ([ADR-0205](../../decisions/ADR-0205-thin-things-come-and-go-step-by-step.md)). Before it, single pixels at thin edges became brighter by more than 20 of 255 within 16 frames, one to two seconds after a motion.
