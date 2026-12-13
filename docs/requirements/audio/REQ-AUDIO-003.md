# REQ-AUDIO-003: A sound placed in the world is quieter with distance and comes from its side

| Field | Value |
|---|---|
| ID | REQ-AUDIO-003 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #574; line G10 of `devlog/roadmap/demo-game.md`; ADR-0027 |
| Crates | `vibe-audio` |

## Requirement

A source that is `spatial` SHALL be heard from the place of its entity by the entity with the `AudioListener`, with a gain by distance and a side as ADR-0027 defines them, computed from the world transforms of the frame.

## Rationale

The player of the demo hears where the hum of a machine is, and that a door opens behind them on the left. The gain by distance and the pan law follow Unity, Godot, OpenAL and the Web Audio API (ADR-0027).

## Acceptance criteria

1. The gain is 1 up to `min_distance`, for both rolloffs.
2. With the `Inverse` rolloff, the gain is `min_distance / distance`: it halves when the distance doubles.
3. With the `Linear` rolloff, the gain falls in a straight line from 1 at `min_distance` to 0 at `max_distance`.
4. The gain is 0 from `max_distance` on, and for a distance that is not a number. A `max_distance` below `min_distance` counts as `min_distance`, and a `min_distance` below 0.01 m as 0.01 m.
5. The side is 1 for a sound straight to the right of the listener (its +X axis), -1 to the left, 0 ahead, above and below, and the sine of the horizontal angle in between.
6. The side turns with the listener: a listener turned a quarter to the left has on its right what was ahead of it.
7. The pan law keeps the power: the squares of the gains of the two channels add up to 2 for every side, and both are 1 in the middle.
8. A source that is not spatial is heard in the middle at full loudness, wherever it is.
9. In an app, a sound that plays is heard with the gains of its place: 4 m to the right with a gain of 1/4, all on the right channel.
10. When the source or the listener moves or turns, the gains of the next frame follow.
11. Without a listener, a spatial source is silent and a source that is not spatial is heard.

## Verification

Tests named `req_audio_003_*` in `crates/vibe-audio/tests/spatial.rs`. Criteria 1 to 8 are pure functions; 9 to 11 mix in an offline output.

| Criterion | Test |
|---|---|
| 1 | `req_audio_003_full_loudness_within_the_min_distance` |
| 2 | `req_audio_003_the_inverse_rolloff_halves_the_amplitude_when_the_distance_doubles` |
| 3 | `req_audio_003_the_linear_rolloff_is_a_straight_line_to_the_max_distance` |
| 4 | `req_audio_003_silent_from_the_max_distance_on` |
| 5 | `req_audio_003_a_sound_on_the_right_is_on_the_right` |
| 6 | `req_audio_003_the_side_turns_with_the_listener` |
| 7 | `req_audio_003_the_pan_law_keeps_the_power` |
| 8 | `req_audio_003_a_sound_that_is_not_placed_is_heard_in_the_middle` |
| 9 | `req_audio_003_a_playing_sound_is_heard_from_its_place_in_the_world` |
| 10 | `req_audio_003_a_sound_follows_the_world_transforms_of_each_frame` |
| 11 | `req_audio_003_without_a_listener_a_placed_sound_is_silent` |

## Notes

A stereo file that is placed in the world is mixed to one channel before the gains. There is no filter by distance, Doppler, cone or occlusion (ADR-0027, Consequences).
