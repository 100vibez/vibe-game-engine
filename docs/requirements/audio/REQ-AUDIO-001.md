# REQ-AUDIO-001: The sound of a source is played from a WAV or Ogg Vorbis file, once or in a loop

| Field | Value |
|---|---|
| ID | REQ-AUDIO-001 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #574; line G10 of `devlog/roadmap/demo-game.md`; ADR-0027 |
| Crates | `vibe-audio` |

## Requirement

The engine SHALL play the file named by the `AudioSource` of an entity, a WAV or an Ogg Vorbis file, once or in a loop, decoded before it plays or while it plays, and SHALL start, pause, resume and stop it when the game asks.

## Rationale

The demo game needs footsteps, doors and levers that play once, a hum that loops, and music that is read from its file while it plays. `vibe-audio` played nothing before: it held an empty type.

## Acceptance criteria

1. A WAV file of 0.1 s plays for 0.1 s, within one span of the mixer (512 frames), at the level of its samples, and then the source no longer plays.
2. A looped source still plays after the end of its file.
3. An Ogg Vorbis file plays decoded at once and streamed, for its length and at the level of its samples; a looped stream plays after the end of its file.
4. The format is told by the content of the file: a WAV file with the name of an Ogg file plays, and the other way round.
5. A file that is missing or is not a sound plays nothing, gives a warning in the log, and does not stop other sources or the app.
6. A source with `autoplay` off plays nothing until `play` is called; after `stop` it is silent.
7. After `pause` the source is silent, and after `resume` it goes on where it was.
8. A source whose entity is despawned stops.

## Verification

Tests named `req_audio_001_*` in `crates/vibe-audio/tests/playback.rs`. They mix the sound in an offline output and measure the samples, so they need no sound device.

| Criterion | Test |
|---|---|
| 1 | `req_audio_001_a_wav_sound_plays_once_and_ends` |
| 2 | `req_audio_001_a_looped_sound_plays_past_its_end` |
| 3 | `req_audio_001_an_ogg_vorbis_file_plays_decoded_at_once_and_streamed`, `req_audio_001_a_looped_stream_plays_past_its_end` |
| 4 | `req_audio_001_the_format_is_told_by_the_content_and_not_the_name` |
| 5 | `req_audio_001_a_file_that_is_missing_or_not_a_sound_plays_nothing` |
| 6 | `req_audio_001_a_sound_waits_for_play_and_stops_when_asked` |
| 7 | `req_audio_001_a_paused_sound_goes_on_where_it_was` |
| 8 | `req_audio_001_a_sound_stops_when_its_entity_is_gone` |

## Notes

The Ogg Vorbis file of the tests, `crates/vibe-audio/tests/files/tone.ogg`, is 3.8 KB; `crates/vibe-audio/tests/files/README.md` says how it was made. The WAV files are written by the tests. The decoder gives the last block of a Vorbis stream whole, so an Ogg file may play up to 1,024 frames of the file longer than its length, with a quiet tail.

### Changed by issue #578

The files of sounds are assets of the stores now (REQ-AUDIO-006): the loading threads of `vibe-engine` read and decode them, and a source plays once its sound is loaded (REQ-AUDIO-007). `vibe-audio` reads no file. Its tests of this requirement put the sound of each new source into the stores with a system of the test, before the systems of sound run, so that they still measure what is played in the frame in which the source appears; the loading itself is tested by REQ-AUDIO-006.

Criterion 5: the line in the log for a file that is missing or is not a sound is now the one of the loading code for every asset (REQ-ASSET-008), "Failed to load the sound '...'", an error and no longer a warning of `vibe-audio`. The criteria do not change.
