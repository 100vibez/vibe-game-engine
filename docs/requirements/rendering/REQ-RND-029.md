# REQ-RND-029: Each job of the frame has a slot, filled by a setting with a default

| Field | Value |
|---|---|
| ID | REQ-RND-029 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | `docs/rendering/design.md`, "Parts that can be replaced"; ADR-0008; ADR-0010; issue #217 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

For each job of the frame that ADR-0010 names as a slot, the technique that does it SHALL be chosen by one setting, which has a default, and every version of a slot SHALL be reached through the same interface.

## Rationale

Studies give more than one good answer for the same job: two encoders for textures, several ways to gather indirect light. A feature used to be a switch that was on or off; `RenderConfig` in `pipeline_config.rs` now has one setting for each slot. Passes handed textures to each other through maps with names as keys. Every pass was named in one function of 730 lines (`build_forward_plus_pipeline`). Pull request #270 made it 18 lines that called one function for each pass, in the order of a list `PASSES` in `pipeline_builder.rs`. A second technique for a job could only be added by editing that list and the shader of every surface. Now the function builds the features of `FrameFeatures` in their order.

## Acceptance criteria

1. The configuration of the renderer has one field for each slot of ADR-0010. Its type lists the engine's versions, and "none" where the frame can do without the job.
2. The default of every field is set in one function. A frame with the default configuration is drawn by a test.
3. No function outside the module of a version names that version, except the one place that turns a setting into a feature.
4. Each version of a slot is drawn by the same picture tests as the others of that slot, with the limits that fit it.
5. A version that is not chosen adds no pass, no texture and no pipeline to the frame. A test counts them.
6. Changing a setting while the game runs changes the picture in the next frame, and features that are still chosen keep what they measured over earlier frames.
7. A feature that needs something that no earlier feature made is reported when the frame is put together, with the name of the feature and of what is missing. Nothing is drawn wrongly in silence.
8. Every public setting of the renderer has an effect that a test shows. There is one model of settings.
9. The shader of a surface contains the code of the chosen versions only.
10. Every value that the code of a feature reads as a setting can be reached from the configuration, and a change of it takes effect while the game runs. Sizes that shape buffers and shaders of a technique are settings of that technique, and follow with its slot.

## Verification

| Criterion | How |
|---|---|
| 1, 3, 8 | Review, and a test for each setting |
| 2, 4, 6 | Picture tests in `crates/vibe-engine/tests/render_features/` |
| 5, 7 | Unit tests on the frame that is put together, without a GPU |
| 9 | A unit test on the text of the shader |
| 8 and 10, for shadows, contact shadows, ambient occlusion, reflections, bloom and FXAA | `every_setting_of_*_changes_the_picture` and `a_setting_changed_while_the_game_runs_gives_the_picture_of_a_fresh_start` in `crates/vibe-engine/tests/render_features/settings.rs` |

Criteria 1 to 8 and 10 have tests since #384 (step 4 of ADR-0010), and 9 since #421 (step 5):

| Criterion | Test |
|---|---|
| 2 | `the_default_frame_draws_the_scene` in `render_features/pipeline.rs` |
| 4 | `every_version_of_every_slot_draws_the_scene` in `render_features/pipeline.rs`, besides the tests of each feature |
| 5 | `a_version_that_is_not_chosen_adds_nothing_to_the_frame` in `crates/vibe-renderer/src/pipeline_builder.rs` (passes, textures and buffers), and `versions_that_are_no_longer_chosen_leave_nothing_in_the_frame` in `crates/vibe-engine/tests/frame_counts.rs` (what the frame draws and makes, on a GPU) |
| 6 | `settings.rs` above, `a_feature_that_stays_chosen_is_kept_and_one_that_is_not_is_dropped` in `pipeline_builder/features.rs`, and `a_new_setting_makes_new_pipelines_only_for_the_pass_it_belongs_to` in `frame_counts.rs` |
| 7 | `a_pass_without_its_input_stops_the_frame_with_its_name` in `pipeline_builder.rs` |
| 9 | `the_shader_of_a_surface_contains_the_chosen_versions_only` in `crates/vibe-renderer/src/pbr/surface_shader.rs`, for all 32 choices of the five slots that reach into the shader of surfaces; `every_shader_of_a_surface_is_valid_and_its_layouts_hold_exactly_its_bindings` beside it validates each with naga and compares its bindings with its layouts |
| 8, 10 | `settings.rs`, for the features named above |
| 8, for `output.depth_format`, `debug.ssr_debug_mode` and `debug.hiz_mip` | `the_format_of_depth_changes_the_picture` and `every_debug_mode_of_reflections_changes_the_picture` in `render_features/settings.rs`, and `the_level_of_the_hiz_view_is_a_setting` in `render_features/debug_views.rs` |
| 1, 3 | Review: `RenderConfig` in `pipeline_config.rs` and `slots.rs`; `FrameFeatures::update` is the one place that turns the configuration into features |

## Notes

The interface is decided in ADR-0010. Which technique fills a slot is decided by the study of its topic (ADR-0005).

Replaces the settings without effect that `devlog/status/rendering.md` lists.
