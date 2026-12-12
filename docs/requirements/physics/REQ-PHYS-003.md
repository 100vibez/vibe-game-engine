# REQ-PHYS-003: Simulation speed is independent of frame rate

| Field | Value |
|---|---|
| ID | REQ-PHYS-003 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Finding #6, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics`, `vibe-core`, `vibe-engine` |

## Requirement

The physics step SHALL run in the fixed-timestep schedule, so that simulated time advances at the same rate regardless of the display refresh rate.

## Rationale

`physics_step` advances the world by a fixed 1/60 s once per rendered frame (`crates/vibe-physics/src/systems.rs:394`). At 144 Hz the simulation runs 2.4 times too fast.

The rationale describes the code before issue #302.

## Acceptance criteria

1. A body in free fall covers the same distance (± 2%) after one second of wall-clock time at frame rates of 30, 60 and 144 Hz.
2. Rendered poses are interpolated between the last two physics states.
3. Pausing the simulation through `PhysicsConfig` stops stepping without accumulating time.

## Verification

Tests that run an app with frames of a given length. Their names begin with `req_phys_003_`.

| Criterion | Test |
|---|---|
| 1 | `a_body_falls_the_same_distance_at_any_frame_rate` in `crates/vibe-physics/tests/plugin.rs` |
| 2 | The tests in `crates/vibe-engine/src/render/extraction/between_steps/tests.rs` and the folder `tests` beside it, and those of `crates/vibe-core/src/step_poses.rs`. See below |
| 3 | `a_pause_stops_the_steps_and_no_time_is_kept_for_later` in `crates/vibe-physics/tests/plugin.rs` |

For criterion 2, the tests read the scene as the renderer gets it:

| What | Test |
|---|---|
| A body with a constant velocity goes the same way in each frame, at 144 frames per second and at 30, 50, 60, 90 and 240. The pose of the last step does not | `a_body_goes_the_same_way_in_each_frame_of_a_fast_display`, `the_way_is_even_at_every_rate_of_the_display` |
| Rotation, the short way, and the scale | `a_body_turns_by_the_same_angle_in_each_frame`, `a_rotation_takes_the_short_way`, `a_body_under_a_mirrored_and_scaled_parent_keeps_its_shape` |
| Children, lights and cameras; a body under a body | `what_is_under_a_body_goes_with_the_picture_of_the_body`, `a_camera_and_a_light_that_are_bodies_are_drawn_between_two_steps`, `a_body_under_a_body_is_drawn_between_its_own_poses` |
| A body that the game puts elsewhere is not drawn on the way | `a_body_that_the_game_puts_elsewhere_is_not_drawn_on_the_way`, `a_body_that_the_fixed_step_puts_elsewhere_is_not_drawn_on_the_way`, `a_body_goes_on_evenly_after_it_was_put_elsewhere` |
| Kinematic bodies | `a_kinematic_body_moved_in_the_fixed_step_goes_evenly`, `a_kinematic_body_that_starts_to_move_does_not_go_back`, `a_body_that_is_moved_in_update_is_drawn_where_it_was_put` |
| The first step, and the end of physics | `a_body_begins_at_the_place_where_it_was_made`, `a_body_whose_physics_is_removed_is_drawn_at_its_transform` |
| Rest, sleep and pause | `a_body_that_stands_still_is_drawn_with_the_same_bits`, `a_body_that_sleeps_costs_nothing`, `a_paused_simulation_stands_still_in_the_picture` |
| The uploads and the shadow maps of a body at rest and in a pause, on the GPU | `a_body_at_rest_uploads_nothing_and_draws_no_shadow_map`, `a_pause_ends_the_work_for_a_body_that_moves` |
| The picture, its shadows and its motion vectors, on the GPU: equal in every byte to a world without physics whose objects stand at the drawn poses | `the_picture_and_its_motion_follow_the_drawn_poses` |
| Game logic reads the pose of the simulation | `game_logic_reads_the_pose_of_the_simulation` |
| A program without physics | `a_program_without_physics_gets_nothing` |

## Notes

Depends on REQ-CORE-002.

**As built (issue #302).** The systems of physics are in the phase `FixedStep`, and `physics_step` advances by `Time::delta`, which in that phase is the step of `FixedTime`. While `PhysicsConfig::paused` is set the step is skipped; the time of those fixed steps is not kept. The test of criterion 1 runs one second of frames and half a step more, so that the rounding of the last frame does not decide whether the last step has run.

**Criterion 2 (issue #322).** [ADR-0022](../../decisions/ADR-0022-poses-between-two-steps.md): `Transform` stays the pose after the last step. Physics keeps the poses before and after it in the resource `StepPoses`, and the code that reads the world for the renderer mixes them.

A body is drawn at its `Transform`, and not between two steps, from the moment the game changes its `Transform` outside the fixed step until the next step. It is then not at a pose of the simulation yet.
