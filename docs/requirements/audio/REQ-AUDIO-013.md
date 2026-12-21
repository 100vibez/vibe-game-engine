# REQ-AUDIO-013: A game can tell how a sound ended and opt into despawning its entity

| Field | Value |
|---|---|
| ID | REQ-AUDIO-013 |
| Area | Audio |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #948, platformer sounds in #928 (PR #953), ADR-0027, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/948#issuecomment-7897069468) |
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

Add `req_audio_013_*` tests in a new `completion.rs` under `crates/vibe-audio/tests/`. Advance the offline mixer in `crates/vibe-audio/tests/common/mod.rs` and the app separately, without sleeps or a device.

| Criterion | Check |
|---|---|
| 1 | Play the same 0.1 s WAV at pitches 1 and 2. Mix partway and through each end. Compare samples and outcomes before and after audio processing. Repeat muted, with a finite `.vsound` and with streamed Ogg allowing up to 1,024 extra file frames. |
| 2 | Disable output, fail loading, pass blank and unhandled names, refuse and displace plays with one voice, exhaust a loop with no samples and stop playing and waiting sources. Check reasons and counts through the fade. With disabled output and a bad name expect no output. In a unit test inside `crates/vibe-audio/src/`, use a test decoder to contrast early exhaustion with reported startup and mid-stream errors. |
| 3 | Mix through a silent tail, several loop boundaries and a pause longer than the sound. Change the loop setting both ways during playback and check that only replay uses the new value. Resume the paused sound to completion. With no stores check waiting, then cancel and check cleanup. |
| 4 | Change the opt-in each way during loading. Check idle stop and pause, resume and stop after completion. In `crates/vibe-engine/tests/audio_scene.rs` check omission and round-trip the opt-in through text and binary scene encoding. |
| 5 | For each outcome with the setting off and on, record two systems' reads in the following update. Check the entity, source and child at frame end and one frame later. Repeat with game logic skipped and with a child source ending one frame later. |
| 6 | Replay and stop before exhaustion, between exhaustion and detection, and after detection. Check the replay's distinctive first samples and its own end. While waiting, mid-play and during observation, remove the source, replace it with autoplay on or off, or despawn manually. Check for old samples, stale outcomes, double removal and lost replacements. In a scene edit test change volume through the registry mid-play and after completion. Check changed gain without a restart and preservation of the outcome and cleanup. |

## Notes

The [failure cleanup decision](https://github.com/100vibez/vibe-game-engine/issues/948#issuecomment-7880802241) covers unavailable output, failed loads, refusal and displacement. The same opt-in cleanup window applies to explicit stop, a cancelled wait and unexpected loop exhaustion. Replay or replacement supersedes pending cleanup. Settle whole-piece music completion with #939.

The current WAV and Vorbis decoders can return end of input for corrupt or truncated data without reporting a mid-stream error. Such a one-shot can only be classified as natural completion. This outcome does not guarantee file integrity.

For [#908](https://github.com/100vibez/vibe-game-engine/issues/908#issuecomment-7880871243), REQ-CORE-028 is Accepted. Runtime deactivation is future work. Deactivation alone must never end a play or trigger removal. Keep disabled scene branches omitted at load time. When activation is supported, cover an initially inactive spawned entity and suspension through a parent. Defer playback, load results and cleanup while inactive. Test play and stop requests before applying pending results on reactivation, preserve explicit pause and allow a full active update before removal. These checks belong with #908.

Keep the playback, scene defaults, waiting and admission rules of [REQ-AUDIO-001](REQ-AUDIO-001.md), [004](REQ-AUDIO-004.md), [005](REQ-AUDIO-005.md), [007](REQ-AUDIO-007.md), [011](REQ-AUDIO-011.md) and [012](REQ-AUDIO-012.md). The public interface, source setting and scene encoding require an accepted G3 decision before implementation. Platformer and demo adoption are separate.
