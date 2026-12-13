# REQ-AUDIO-007: A source plays once its sound is loaded, and no frame waits for it

| Field | Value |
|---|---|
| ID | REQ-AUDIO-007 |
| Area | Audio |
| Priority | High |
| Status | Verified |
| Source | Issue #578; decision 9 of `docs/decisions/ADR-0013-assets.md`; the addition of issue #578 to `docs/decisions/ADR-0027-sound.md` |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

A request to play a source whose sound is not loaded SHALL wait, without making a frame wait, and the sound SHALL start from its beginning in the frame in which it becomes loaded. A request whose sound fails SHALL play nothing.

## Rationale

With REQ-AUDIO-006 a sound is loaded some frames after its source appears. A source that starts by itself would otherwise be lost, and a game that calls `play` in the frame in which it spawns a source would have to wait for the sound itself. Decision 9 of ADR-0013 says that an asset may appear later than the entity that names it, and that the engine has no setting that makes a frame wait.

## Acceptance criteria

1. A source that starts by itself, whose sound is loading, does not play, and `AudioOutput::is_waiting` says that it waits. In the frame in which its sound becomes loaded, it plays, from the first sample of the file.
2. `play` on a source whose sound is not loaded waits in the same way.
3. `stop` on a source that waits ends the wait: the source does not play when its sound becomes loaded.
4. A source whose entity is despawned, or that loses its `AudioSource`, while it waits does not play.
5. A source whose sound fails does not play and no longer waits. So does a source that names no file, or a name that no system of the assets loads; the log says so once for each name.
6. A source of a sound that is loaded already, by another source or by a hold, plays in the frame in which it appears.
7. A streamed source waits for the file of its sound in the same way, and is decoded while it plays.
8. Without a sound output nothing waits.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_audio_007_a_source_waits_for_its_sound_and_starts_from_its_beginning` in `crates/vibe-audio/tests/waiting.rs`; `req_audio_006_frames_go_on_while_a_sound_is_read` in `crates/vibe-engine/tests/audio_assets.rs`, with the loading threads |
| 2, 3 | `req_audio_007_play_waits_and_stop_cancels` in `crates/vibe-audio/tests/waiting.rs` |
| 4 | `req_audio_007_a_source_that_is_gone_does_not_play_later` in `crates/vibe-audio/tests/waiting.rs` |
| 5 | `req_audio_007_a_source_whose_sound_fails_does_not_play`, `req_audio_007_a_sound_that_nothing_can_load_does_not_wait` and `req_audio_007_a_name_that_nothing_loads_does_not_wait` in `crates/vibe-audio/tests/waiting.rs` |
| 6 | `req_audio_006_a_held_sound_stays_and_plays_at_once` in `crates/vibe-engine/tests/audio_asset_uses.rs` |
| 7 | `req_audio_006_the_stores_answer_with_the_state_and_the_data_of_a_sound` in `crates/vibe-engine/tests/audio_assets.rs`, and `req_audio_006_the_sounds_of_scenes_go_into_a_pack_and_play_from_it` in `crates/vibe-engine/tests/audio_asset_uses.rs` |
| 8 | `req_audio_007_without_an_output_nothing_waits` in `crates/vibe-audio/tests/waiting.rs` |

The tests of `vibe-audio` set the state of a sound by hand, so that it stays loading until the test gives its data. They use an offline output and need no sound device.

## Notes

A sound that waits starts late, by the time that its file takes to load; a footstep can be heard after the step. A game that needs a sound at once holds it before (`AssetHolds`), or waits for the mark `WaitingForAssets` to go before it shows the level.

`pause` on a source that waits is kept: its sound starts paused when it is loaded, and `resume` plays it from its beginning (`req_audio_007_a_source_paused_while_it_waits_starts_paused` in `crates/vibe-audio/tests/waiting.rs`). `resume` before that takes the pause back.

The systems of sound run in the group `AudioSystems`, after the systems of the assets in the phase `Derive`. So a sound that becomes loaded in a frame plays in that frame.
