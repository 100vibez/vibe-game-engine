# REQ-AUDIO-031: A game makes the samples of a sound while it plays

| Field | Value |
|---|---|
| ID | REQ-AUDIO-031 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1651, needed for the example of #1589 |
| Crates | `vibe-audio` |

## Requirement

A game SHALL be able to give the engine a sound whose samples a function of the game computes while the sound plays, and an `AudioSource` SHALL play it as it plays any other sound.

## Rationale

The pulses of the engine of a car come at 63 a second at idle and at 560 at the end of the dial. Each keeps its length while the time between them changes. A recorded loop that is played faster shortens the pulses as well. A copy of the engine that comes back from a wall some hundredths of a second later, and two knocks at a distance that is exact to the sample, need the samples too, not the picture that is drawn at the time.

A `.vsound` description is set before its play starts ([ADR-0118](../../decisions/ADR-0118-sounds-computed-from-a-description.md)). The rain, the wind, the water and the fire of the engine follow the game while they play, but a game cannot add a kind of its own.

## Acceptance criteria

1. `Sound::made_by` takes a function that starts a play. That function gets the frames that the output takes in a second and gives a function that the engine calls for each frame.
2. A number that the game changes while the sound plays is heard in the next buffer.
3. A sound that is not placed in the world keeps its left and its right side. Volume, group, pitch, place, pause, stop and the limit on voices work as for a sound from a file.
4. The play ends when the function gives no frame. A source that loops starts a new play then. A function that gives no frame at all ends a looped source too.
5. A sample that is not a finite number is played as silence.

## Verification

`crates/vibe-audio/tests/made_by_the_game.rs`, on an offline output of 48 kHz.

| Criteria | Test |
|---|---|
| 1, 3 | `req_audio_031_the_function_gets_the_rate_of_the_output_and_each_side_is_kept` |
| 2 | `req_audio_031_a_number_of_the_game_is_heard_while_the_sound_plays` |
| 3 | `req_audio_031_it_pauses_and_stops_as_any_other_sound` |
| 4 | `req_audio_031_the_sound_ends_when_the_function_does_and_a_loop_starts_a_new_play` |
| 4, 5 | `req_audio_031_a_loop_without_a_frame_ends_and_a_sample_that_is_no_number_is_silent` |

## Notes

The function runs on the thread of the sound device. A function that takes too long makes gaps in every sound, and the engine does not measure it.
