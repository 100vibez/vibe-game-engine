# REQ-AUDIO-013: A game can tell how a sound ended and opt into despawning its entity

| Field | Value |
|---|---|
| ID | REQ-AUDIO-013 |
| Area | Audio |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #948, platformer sounds in #928 (PR #953), ADR-0027, [ADR-0152](../../decisions/ADR-0152-how-a-sound-ended.md), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/948#issuecomment-7897069468) |
| Crates | `vibe-audio`, `vibe-engine` |

## Requirement

The engine SHALL let a game read how the current play of an `AudioSource` ended and, if enabled on that source, automatically despawn its entity after one full active game update for observation.

## Rationale

The platformer keeps every effect for two seconds in `examples/platformer/src/sound.rs`. Loading, pitch and pauses change when a sound ends. In `crates/vibe-audio/src/systems.rs`, `play_voices` forgets an empty player. Both `AudioOutput::is_playing` and `is_waiting` can be false for a paused, stopped or finished sound. A game may want to advance only on natural completion, yet retire a temporary effect even when no device or voice was available.

## Acceptance criteria

1. Each play that ends without being superseded has one readable outcome. The first audio update that observes a non-looping decoded file, stream or computed `.vsound` run out of samples reports natural completion, even at zero volume. Early end of input without a reported decoder error counts as exhaustion. Use the loop setting at voice start for that entire voice. Sources of the same sound finish independently.
2. The game can distinguish natural completion, no output, load or decoding failure, voice refusal, displacement, unexpected loop exhaustion and explicit stop (including cancellation while waiting). Report the first outcome detected. Process requests before checking for an end. For a new play check output first, then loading and decoder startup, then voice admission. A reported error takes precedence over exhaustion. A decoder error reported at startup or mid-stream counts as failure. A blank name or a name no loader handles with the stores present also fails. A terminal play neither waits nor occupies a voice. A displaced voice may finish fading without another outcome.
3. Idle, silence alone, a normal loop boundary, pause and a pending load have no outcome. Resume continues the play. With output available but the asset stores absent, a named sound still waits as in [ADR-0027](../../decisions/ADR-0027-sound.md). A stop cancels that wait just like any other.
4. Take the despawn setting when processing `play` or autoplay, before checking output or loading. Later changes apply to the next play. By default, including scenes that omit the setting, the entity stays and the outcome remains readable. Reads, pause, resume and stop leave a recorded outcome unchanged. Stopping an idle source does nothing.
5. An outcome detected in `Phase::Derive` of frame N stays readable on the entity throughout `Phase::Update` of frame N+1. Today every spawned entity is active. This update counts even if the game skips its own systems while paused. With automatic despawn enabled, remove the entity and its descendants by the end of frame N+1 ([REQ-CORE-004](../core/REQ-CORE-004.md), criterion 3), subject to criterion 6. Removal of an ancestor also removes a descendant source, even during its observation window.
6. Replay, source removal and despawn by the game or through an ancestor supersede the old play at any time before cleanup. Cancel its wait, stop its voice and discard its outcome and pending cleanup. Replay starts from the beginning under the usual loading and voice limits. Removing and adding a source, even in one frame, creates a replacement. It follows its own request or, absent one, starts only if autoplay is enabled. Editing a value, including re-inserting the component through the registry without removing it, preserves the current play, outcome and pending cleanup. A stop processed before exhaustion is observed reports explicit stop. No stale result or removal reaches a new play, source or entity.

## Verification

Tests named `req_audio_013_*` in `crates/vibe-audio/tests/completion.rs`. They read the offline mixer of `crates/vibe-audio/tests/common/mod.rs` apart from the frames of the app, without sleeps or a device. `AudioOutput::ended` gives the end, and `AudioSource::despawned_when_ended` is the setting (ADR-0152).

| Criterion | Check |
|---|---|
| 1 | `a_sound_that_runs_out_has_finished`: the same 0.1 s WAV at pitches 2 and 1, muted, a file of silence, a finite `.vsound` and the streamed Ogg file of the tests, with 1,024 extra file frames allowed. Each is `None` before its end and `Finished` in the first frame after it. Sources of the same file end apart |
| 2 | `a_sound_that_cannot_be_played_has_failed`: bytes that no decoder starts, streamed and decoded whole, a missing file and a blank name are `Failed`; a WAV file cut in half is `Finished`. `without_an_output_a_play_ends_at_once`: `NoOutput`, also for a blank name. `the_limit_on_voices_and_an_empty_loop_are_told_apart`: `Displaced` and `Refused` with one voice, no other end through the fade, and `LoopRanOut` for a looped stream without samples. `a_stop_ends_a_play_and_a_wait`: `Stopped`. A name that no system of the assets loads fails as the `req_audio_007_*` tests show, through the same branch |
| 3 | `a_pause_and_a_loop_are_not_an_end`: a pause four times longer than the sound and several loop boundaries end nothing; a change of `looped` during a play is used by the next play only; the paused sound resumes to `Finished`. `a_stop_ends_a_play_and_a_wait`: without asset stores the sound waits, and a stop cancels the wait |
| 4 | `the_setting_is_taken_when_a_play_starts`: the setting is changed both ways while a play goes on, and only the value at the start counts. Pause, resume and stop after the end leave it. A stop of an idle source gives no end. `req_audio_013_the_despawn_setting_goes_through_the_encoding` in `crates/vibe-engine/tests/audio_scene.rs`: left out it is off, and it goes through the text and binary encoding |
| 5 | `the_game_reads_the_end_for_one_frame_before_the_entity_goes`: two systems of the game in `Update` read the end in the next frame. The entity and a child are gone at the end of that frame with the setting, and stay without it. `every_end_gets_the_frame_before_the_entity_goes`: the same for `Refused`, `Failed` and `Stopped`. `a_child_source_goes_with_its_ancestor`: a looping child source goes with its parent in that frame, gets no end, and its voice is free for two new sounds at once |
| 6 | `a_new_play_replaces_the_end_and_the_despawn`: a replay in the frame before the despawn keeps the entity, starts from the first samples and ends on its own. `a_stop_before_the_end_is_seen_is_a_stop`. `a_replaced_source_is_new_and_an_edited_one_is_not`: removed and added in one frame, the source follows its own autoplay and has no old end; given again without removal, with another volume, it keeps its end and its despawn. `a_removed_source_leaves_nothing_behind`: removal and despawn by the game during the frame of observation. `a_removed_source_frees_its_voice_in_the_same_frame`: with one voice, a Music source removed in the frame in which an effect starts holds no voice, and a source removed before a stronger one starts is not displaced | `an_edit_keeps_the_play_and_the_end`: a change of volume mid-play changes the gain without a restart, and one after the end keeps the end |

The decoders that the engine uses report an error only when they start. After that they end the samples without an error, so a test decoder that reports one mid-stream has nothing to be compared with: a file cut short is `Finished`, as the notes say. `crates/vibe-audio/src/ended.rs` has a unit test of the bookkeeping: the first end stays, and the despawn comes one run of the systems later.

## Notes

The [failure cleanup decision](https://github.com/100vibez/vibe-game-engine/issues/948#issuecomment-7880802241) covers unavailable output, failed loads, refusal and displacement. The same opt-in cleanup window applies to explicit stop, a cancelled wait and unexpected loop exhaustion. Replay or replacement supersedes pending cleanup. Settle whole-piece music completion with #939.

The current WAV and Vorbis decoders can return end of input for corrupt or truncated data without reporting a mid-stream error. Such a one-shot can only be classified as natural completion. This outcome does not guarantee file integrity.

For [#908](https://github.com/100vibez/vibe-game-engine/issues/908#issuecomment-7880871243), REQ-CORE-028 is Accepted. Runtime deactivation is future work. Deactivation alone must never end a play or trigger removal. Keep disabled scene branches omitted at load time. When activation is supported, cover an initially inactive spawned entity and suspension through a parent. Defer playback, load results and cleanup while inactive. Test play and stop requests before applying pending results on reactivation, preserve explicit pause and allow a full active update before removal. These checks belong with #908.

Keep the playback, scene defaults, waiting and admission rules of [REQ-AUDIO-001](REQ-AUDIO-001.md), [004](REQ-AUDIO-004.md), [005](REQ-AUDIO-005.md), [007](REQ-AUDIO-007.md), [011](REQ-AUDIO-011.md) and [012](REQ-AUDIO-012.md). The public interface, source setting and scene encoding are decided in [ADR-0152](../../decisions/ADR-0152-how-a-sound-ended.md). Platformer and demo adoption are separate.
