# REQ-RND-177: A game can limit how far ambient occlusion looks on the screen

| Field | Value |
|---|---|
| ID | REQ-RND-177 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1760, from a dashboard in front of the eye of a driver |
| Crates | `vibe-renderer` |

## Requirement

A game SHALL be able to set the most that the radius of screen-space ambient occlusion covers on the screen, as a part of the height of the picture. Without the setting the picture SHALL stay as it is.

## Rationale

The radius of ambient occlusion is a distance in the world. On the screen it covers the more of the picture the closer a surface is: at 1080 lines about 100 pixels at 5 m, and 700 to 1,200 pixels on a dashboard. The number of samples stays the same, so they lie far apart in the depth, where each one is slow to read.

It is a setting and not a rule, because a limit takes shade away (see [What a viewer misses](#what-a-viewer-misses)).

## Acceptance criteria

1. `SsaoSettings::largest_reach` is the most that the radius covers, as a part of the height of the picture. Where the radius would cover more, no sample lies further away than that. What is nearer still counts.
2. Where the radius covers less than the setting, the setting changes nothing. `None`, the default of every level, sets no limit. Zero, a negative number and a number that is none (NaN) set no limit either.
3. It is a part of the height and not a number of pixels, so the limit begins at the same distance at every size of the window and with every render scale.

## What a viewer misses

**A limit makes corners lighter that are nearer than the distance where it begins.** That distance is `radius / (2 × tan(view / 2) × largest_reach)`, with the angle of view from top to bottom. With a tenth of the height, a radius of 0.5 m and 60 degrees it is 4.3 m. At 1 m the samples then reach 12 cm instead of 50. The limit is meant for things that are always close to the eye and small, like a dashboard. It is not for a room: a corner of floor and wall seen from 2.3 m was 74 % open with it, where 63 % is right.

## Verification

| Criterion | Test |
|---|---|
| 1 | `close_to_the_eye_the_samples_stay_within_the_largest_reach` in `render_features/ambient_occlusion.rs`, and `every_setting_of_ambient_occlusion_changes_the_picture` in `render_features/settings.rs` |
| 2 | `further_away_the_largest_reach_changes_nothing` in `render_features/ambient_occlusion.rs`, and `only_a_part_greater_than_zero_limits_the_reach` in `crates/vibe-renderer/src/ssao/tests.rs`. The tests of REQ-RND-017 are as they were |
| 3 | `the_largest_reach_is_a_part_of_the_height` in `render_features/ambient_occlusion.rs` |

Measured on an Apple M5 at 1920×1080, level High, in motion between 14 and 54 m of a drive through a wood, two runs each, before this was implemented and with a limit of 105 pixels, a tenth of the height: from the driver's seat the pass took 1.52 to 1.66 ms instead of 2.07 to 2.35 ms, and the whole frame 15.97 ms instead of 16.90 ms. Behind the car nothing changed.

## Notes

The time cannot be checked by CI, which has no real GPU.
