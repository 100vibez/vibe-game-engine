# REQ-RND-105: Bounced light never changes at once in the picture

| Field | Value |
|---|---|
| ID | REQ-RND-105 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1330, issue #1322, tracker #1353 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

Whatever changes in a scene, the light that bounces SHALL change in the picture in steps that the eye does not see, from the first picture on. It SHALL arrive at the light of the scene as it is now, whatever light the scene had before.

## Rationale

Probes measure a part of the light in each frame. What they know can change at once: when a scene starts, when a lamp is switched, when objects arrive or when a probe comes into use. Each such change was a jump in the picture.

Probes also read each other. In a bright room, a third of the light of a lamp that had been turned off stayed on the walls for as long as nothing else changed (#1322).

**The trade.** Smaller steps are seen less, and the light arrives later. A game with a lamp that a player switches may want larger steps. So the largest step is a setting of the scene. In a grey test room, 90 % of the light of a lamp that is switched on has arrived after:

| Frames a second | Default, steps of 2 | At once, step 0 |
|---|---|---|
| 30 | 3.4 s | 1.2 s |
| 60 | 1.7 s | 0.6 s |
| 120 | 1.7 s | 0.3 s |

The measuring itself is the time in the last column: the probes are measured in turn, 1,024 in a frame. Below 60 frames a second the light takes longer, because no frame takes more than a step: at 20 a second, three times as long as at 60. What the probes keep for this takes 5.2 MB of video memory for each 4,096 of them.

## Acceptance criteria

A part is a square of 24 × 24 pixels, and a step is counted in the 255 between black and white.

1. When a lamp is switched on or off, with or without a glowing body, no part changes by more than 2 between two frames through bounced light. The exposure of the camera and of the output, the automatic exposure, and a contrast of the colour grading up to 2.2 are counted (above: #1426).
2. The light arrives where it would have arrived at once, within 1 % of the mean of the picture.
3. In a closed room whose only lamp is turned off, nothing is left of its light once the probes rest: at most 1 of 255 in any part of the picture. This holds for walls that give back up to 95 % of the light, and after light that was a thousand times brighter than white. A lamp that is turned on late gives the same picture as one that was on from the start, within 1 % of the mean. A lamp that lights a small patch, which few rays of a probe find, does not make the picture wander: once its light has arrived, no part is farther than 15 from where it rests.
4. `SceneBouncedLight::largest_step` sets the largest step. The default is 2. At 0 the picture shows at once what was measured. Steps above 0 and below 0.1 count as 0.1.
5. Up to 60 frames a second, each frame takes a whole step. Above, the step gets smaller, so that light takes as long as at 60.
6. The first scene of a program, and a scene that a game changes to with `Scenes::change_to_in_background`, is shown only when each probe has measured its light `SceneBouncedLight::rounds_before_picture` times, or after 2 seconds. The default is 40. `Scenes::change_to` and `Scenes::load` show the scene at once, and its first pictures may step (#1420).
7. A probe that comes into use starts from the light of the probes that see it. It takes no light through a wall. One that an object covers makes no step when it falls out of use.
8. A change of the light alone does not change which places a probe sees.
9. The settings can be written in a scene file and edited in the editor.
10. A volume of probes that appears while the light changes makes no step above 2.
11. Light far above white does not wait: in a room whose walls are brighter than white, every part of the picture is under 1 of 255 within 5 seconds after the only lamp goes off, and no surface, light or dark, changes by more than 2 between two frames.
12. By default, 90 % of the light of a lamp that is switched on or off has arrived within 120 frames, 2 seconds at 60 frames a second, in a grey room.

## Verification

| Criterion | How |
|---|---|
| 1 to 4 | The `req_rnd_105_*` tests in `even_light.rs`, on the GPU. This file and the others without a folder are in `crates/vibe-engine/tests/render_features` |
| 1 | Also `req_rnd_105_steps_stay_small_when_the_picture_gets_a_higher_exposure` and `req_rnd_105_steps_stay_small_with_another_contrast` in `even_light_limits.rs` |
| 3 | Also `req_rnd_105_the_whitest_rooms_go_dark_when_their_lamp_goes_off`, `req_rnd_105_light_a_thousand_times_white_leaves_nothing_behind` and `req_rnd_105_the_light_of_a_narrow_lamp_does_not_wander` in `even_light_limits.rs`, and `old_light_leaves_the_probes_and_the_noise_stays_low` in `crates/vibe-renderer/src/gi/rounds.rs` |
| 4 | Also `req_rnd_105_a_larger_step_shows_light_sooner` in `light_over_time.rs` |
| 4, 5 | The unit tests in `crates/vibe-renderer/src/gi/even.rs` |
| 5 | `req_rnd_105_at_120_frames_a_second_light_takes_twice_the_frames` in `light_over_time.rs` |
| 6 | `light_before_the_picture.rs`, and `req_rnd_105_a_scene_says_how_often_its_light_is_measured_before_it_is_shown` in `crates/vibe-engine/src/open_worlds/holding/tests.rs` |
| 7 | `req_rnd_105_a_probe_that_comes_into_use_starts_from_the_light_around_it`, `req_rnd_105_a_new_probe_takes_no_light_through_a_wall` in `light_over_time.rs`, and `req_rnd_105_a_box_that_covers_a_probe_makes_no_later_step` in `even_light_limits.rs` |
| 8 | `req_rnd_105_a_probe_goes_on_however_often_the_light_changed` in `crates/vibe-renderer/src/gi/probes/stamp_tests.rs`, on the GPU |
| 9 | `req_rnd_105_a_scene_says_how_evenly_bounced_light_changes` in `crates/vibe-engine/src/scene_settings/tests.rs`, `crates/vibe-scene/src/registry/described.rs`, and `crates/vibe-editor/tests/environment/bounced_light.rs` |
| 10 | `req_rnd_105_a_volume_that_comes_while_the_light_changes_makes_no_step` |
| 11 | `req_rnd_105_a_wall_brighter_than_white_goes_dark_soon_and_evenly` |
| 12 | `req_rnd_105_by_default_light_arrives_within_two_seconds` in `light_over_time.rs` |

## Notes

Light that falls straight from a lamp changes at once, as it should. This requirement is about the light that bounces.

[ADR-0184](../../decisions/ADR-0184-bounced-light-changes-in-small-steps.md) has the method, the times until light arrives and the limits.
