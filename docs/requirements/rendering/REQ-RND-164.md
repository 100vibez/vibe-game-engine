# REQ-RND-164: A wind makes the ripples of level water

| Field | Value |
|---|---|
| ID | REQ-RND-164 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1736, from a pond that looked oily and dead |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A scene SHALL be able to give level water a wind, with a speed, a direction and gusts. The water SHALL then have the waves that such a wind makes on water of that size, each at the speed that gravity and surface tension give it. A wave that is too small for a pixel SHALL make the water rough there, on every level of quality, so that the path of the sun does not flicker when a camera drives past. Water that has no wind SHALL keep its picture.

## Rationale

The ripples of `LevelWater` alone are three waves of 7.3, 4.5 and 2.2 m, the same on every water and in all weather. Two things decide how real water looks from a road beside it, and neither is in them: the wind lays short waves over it, which mix the bank with the high sky, and most of these are smaller than a pixel. From an eye at 1.2 m, a pixel of a picture with 1080 rows is about 9 cm deep on water 10 m away, and 1.4 m deep at 40 m.

## Acceptance criteria

1. `WaterWind` on the entity of a `LevelWater` has the speed of the wind in m/s, where it blows to, how much the gusts differ from the mean, and how far the wind has gone over open water. A `LevelWater` without the component gives the picture that it gave before, bit for bit, also after the component was there and was taken away. `LevelWater::ripples` multiplies the slopes of these waves, too.
2. Each wave goes at the speed `sqrt(g / k + T k)` of its length, within 1 %, and with the wind.
3. The mean square slope of all waves together is that of the wind (Cox and Munk, 1954), less what is missing on water that is too small for long waves. It is the same with any number of drawn waves. What is not drawn, and what a pixel cannot show, is in the roughness. So the path of the sun on far water has the same light with 4 waves as with 16, within 10 %.
4. The longest waves come from the speed of the wind and from the open water before them (Hasselmann and others, 1973): between 30 and 50 cm on a pond of 100 m in 3 m/s. Below 0.8 m/s there are none. Gusts are a part of the mean speed, so in still air nothing moves.
5. In a drive past a pond at 20 m/s, with the eye at 1.2 m and the sun over the far bank, the path of the sun 12 to 50 m away changes from frame to frame by less than 5 of 255, as the mean of `|a - 2b + c|` over each three frames. This holds on every level, with and without the mirrored view, and without smoothing. No pixel of the path is white there, since a white one cannot flicker.
6. The waves are at the time of the world, as the ripples without a wind are. While its clock stands, they stand.
7. Where the water has a map of its depth, the ripples are calmer near the bank.
8. The mirrored view is cut to what the water can show (REQ-RND-093). No part of the water looks past that cut, up to a wind of 25 m/s with the strongest gusts.
9. `RenderConfig::water_waves` says how many waves are drawn: 4, 8, 12 or 16. It is a setting of the project. The wind is the same with all.

## The levels of quality

| Level | Waves (`WaterWaves::of`) | Looks into the mirrored picture, where there is one |
|---|---|---|
| Low | 4 | 6 |
| Medium | 8 | 8 |
| High | 12 | 10 |
| Ultra | 16 | 16 |

Low is made for the graphics processor of a phone: four waves, and no mirrored view unless the project asks for one. What makes the path of the sun calm (criterion 5) is on there, too. With four waves it costs less than 0.01 ms of the 0.20 ms that the wind takes at 2560 × 1440 on an Apple M5. No phone has been measured.

## A fault that is kept

Water without a `WaterWind` keeps its three waves as they were, since no picture may change that nobody asked to change. They are not a model for anything: each turns at a speed that no water has, and the shortest is the slowest.

| Length | It turns at | Gravity gives |
|---|---|---|
| 7.3 m | 1.1 radians a second | 2.9 |
| 4.5 m | 0.83 | 3.7 |
| 2.2 m | 0.65 | 5.3 |

They are so long and so flat that they do not flicker: in the drive of criterion 5 they measure 0.3 of 255.

## What a viewer misses

- **On Low and Medium:** near water has fewer crests, and what is not drawn makes it a little duller.
- **With few looks into the mirrored picture (Low):** a tall thing on the bank can stand in the water more than once, one image fainter than the other.
- **On every level:** the waves do not lift the edge of the water, and have no foam. Nothing makes a wake. A wind does not hide behind a wood: the still patches of the gusts lie anywhere.

## Limits

- The picture of the mirrored view ends a little outside the picture of the camera. A steep ripple that looks past it gets the last row or column.
- The cut of the mirrored view (criterion 8) is wide with a wind, since a steep ripple can show the high sky and what stands beside the pond. The nearer the water, the less it saves.
- The waves of `WaterWind` have no memory: a wind that a game changes changes all of them at once.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_164_water_without_a_wind_is_as_it_was` in `crates/vibe-engine/tests/render_features/level_water_wind.rs`; `scripts/same_pictures.sh` |
| 2 | `req_rnd_164_each_wave_goes_at_the_speed_of_its_length` in `crates/vibe-renderer/src/water/wind.rs` |
| 3 | `req_rnd_164_all_counts_of_waves_are_as_steep_as_the_wind` in the same file, `req_rnd_164_far_water_shows_the_sun_with_four_waves_as_with_sixteen` in `level_water_wind.rs` |
| 4 | `req_rnd_164_a_pond_has_shorter_waves_than_a_lake` and the test of criterion 3 in `wind.rs` |
| 5 | `req_rnd_164_the_sun_on_far_water_does_not_flicker_in_a_drive_past`. Without the fold into the roughness it measures 20 with four waves in place of 4, and fails |
| 6 | `req_rnd_164_the_ripples_of_a_wind_are_at_the_time_of_the_world` |
| 7 | `req_rnd_164_the_water_is_calmer_near_its_bank` |
| 8 | `req_rnd_164_the_strongest_wind_never_looks_past_the_part_that_is_drawn` in `crates/vibe-renderer/src/water/mirror.rs`, and `req_rnd_164_the_steepest_slope_is_that_of_a_small_ripple_on_a_steep_wave` in `wind.rs`; `req_rnd_164_the_mirror_of_a_strong_wind_has_what_stands_beside_the_pond` in `level_water_wind.rs` |
| 9 | `req_rnd_164_a_project_chooses_how_many_waves_its_water_has` in `crates/vibe-renderer/src/render_choices/tests.rs` |

The method, its cost and what was tried are in [ADR-0231](../../decisions/ADR-0231-level-water-is-lit-once-before-the-reflections.md).
