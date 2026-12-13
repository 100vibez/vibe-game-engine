# REQ-AUDIO-002: A game sets the volume and the pitch of a source, and the volume of music and effects

| Field | Value |
|---|---|
| ID | REQ-AUDIO-002 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #574; line G10 of `devlog/roadmap/demo-game.md`; ADR-0027 |
| Crates | `vibe-audio` |

## Requirement

The amplitude of a sound SHALL be its samples times the `volume` of its source, times the volume of its group (`Music` or `Effects`) and the master volume of `AudioVolumes`, and it SHALL play at `pitch` times its speed. A change of any of them SHALL reach a sound that plays in the next frame.

## Rationale

A game lets its players turn music and effects down on their own, makes a door quieter than an explosion, and plays one footstep at several pitches so that steps do not all sound the same.

## Acceptance criteria

1. A source with `volume` 0.5 is heard at half the amplitude of its file.
2. A file of 0.2 s with `pitch` 2 plays in 0.1 s, and with `pitch` 0.5 in 0.4 s, each within 600 frames of 48 kHz.
3. With the volume of `Music` at 0, a source of `Music` is silent and a source of `Effects` is heard at its level.
4. The master volume applies to every group: with master 0.5, music 1 and effects 0.5, the factors are 0.5 and 0.25.
5. A change of the volume of a source or of a group reaches a sound that plays in the next frame.
6. A change of the pitch reaches a sound that plays in the next frame: the rest of the file plays at the new speed.

## Verification

Tests named `req_audio_002_*` in `crates/vibe-audio/tests/volume.rs`, in an offline output.

| Criterion | Test |
|---|---|
| 1 | `req_audio_002_the_volume_of_a_source_scales_its_amplitude` |
| 2 | `req_audio_002_a_pitch_of_two_plays_in_half_the_time` |
| 3 | `req_audio_002_a_group_that_is_turned_down_is_silent_and_the_other_is_not` |
| 4 | `req_audio_002_the_master_volume_applies_to_every_group` |
| 5 | `req_audio_002_a_change_reaches_a_playing_sound_in_the_next_frame` |
| 6 | `req_audio_002_a_change_of_pitch_reaches_a_playing_sound` |

## Notes

A gain moves to its new value within about 5 ms of the sound, so that a change gives no click. A speed is taken at the start of each span of 512 frames of the file. A pitch below 0.01 counts as 0.01, and a negative volume as 0.
