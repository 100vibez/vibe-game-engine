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
| 30 | 3.5 s | 1.2 s |
| 60 | 1.7 s | 0.6 s |
| 120 | 1.7 s | 0.3 s |

The measuring itself is the time in the last column: the probes are measured in turn, 1,024 in a frame. Keeping what was measured last beside the average takes 2 MB of video memory for each 4,096 probes.

## Acceptance criteria

A part is a square of 24 × 24 pixels, and a step is counted in the 255 between black and white.

1. When a lamp is switched on or off, with or without a glowing body, no part changes by more than 2 between two frames through bounced light.
2. The light arrives where it would have arrived at once, within 1 % of the mean of the picture.
3. In a closed room whose only lamp is turned off, nothing is left of its light once the probes rest: at most 1 of 255. A lamp that is turned on late gives the same picture as one that was on from the start, within 1 % of the mean.
4. `SceneBouncedLight::largest_step` sets the largest step. The default is 2. At 0 the picture shows at once what was measured.
5. Up to 60 frames a second, each frame takes a whole step. Above, the step gets smaller, so that light takes as long as at 60.
6. A scene is shown only when each probe has measured its light `SceneBouncedLight::rounds_before_picture` times, or after 2 seconds. The default is 40.
7. A probe that comes into use starts from the light of the probes that see it. It takes no light through a wall.
8. A change of the light alone does not change which places a probe sees.
9. The settings can be written in a scene file and edited in the editor.
10. A volume of probes that appears while the light changes makes no step above 2.
11. Light far above white does not wait: in a room whose walls are brighter than white, every part of the picture is under 1 of 255 within 5 seconds after the only lamp goes off, and no surface, light or dark, changes by more than 2 between two frames.

## Verification

| Criterion | How |
|---|---|
| 1 to 4 | The `req_rnd_105_*` tests in `crates/vibe-engine/tests/render_features/even_light.rs`, on the GPU |
| 3 | Also `old_light_leaves_the_probes_and_the_noise_stays_low` in `crates/vibe-renderer/src/gi/grid/tests.rs` |
| 5 | The unit tests in `crates/vibe-renderer/src/gi/even.rs` |
| 6 | `light_before_the_picture.rs` in the same folder as `even_light.rs`, and `req_rnd_105_a_scene_says_how_often_its_light_is_measured_before_it_is_shown` in `crates/vibe-engine/src/open_worlds/holding/tests.rs` |
| 7 | `req_rnd_105_a_probe_that_comes_into_use_starts_from_the_light_around_it`, and `the_sky_under_a_floor_does_not_light_the_foot_of_its_walls` in `indirect_light.rs` |
| 8 | The walks of the public street with `tools/benchmark`; the numbers are in the decision record |
| 9 | `crates/vibe-scene/src/edits/settings.rs` and `crates/vibe-editor/tests/environment/bounced_light.rs` |
| 10 | `req_rnd_105_a_volume_that_comes_while_the_light_changes_makes_no_step` |
| 11 | `req_rnd_105_a_wall_brighter_than_white_goes_dark_soon_and_evenly` |

## Notes

Light that falls straight from a lamp changes at once, as it should. This requirement is about the light that bounces.

[ADR-0184](../../decisions/ADR-0184-bounced-light-changes-in-small-steps.md) has the method, the times until light arrives and the limits.
