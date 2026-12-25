# REQ-INPUT-020: Recorded input waits until the game can take the next action

| Field | Value |
|---|---|
| ID | REQ-INPUT-020 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #1185, needed by #913 (REQ-DEMO-018 criteria 3 and 5 in #1186), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1185#issuecomment-7897065843) |
| Crates | `vibe-input`, `vibe-core`, `vibe-engine` |

## Requirement

A game SHALL be able to opt into recording and playing input by game step across a load, so that the next step receives its reports exactly once when the game is ready, however many frames the load takes.

## Rationale

Start can request a level whose first action is a jump. If loading takes longer during playback, the jump can reach the loading screen. Adding empty frames guesses how long the read will take. The standalone game must keep drawing and processing the load.

At `bafd9474`, `crates/vibe-input/src/systems.rs` runs `play_input` then `record_input` before the frame clock. In `player.rs` playback advances on each active frame, and in `recorder.rs` every recording frame is appended. Neither waits for a destination.

## Acceptance criteria

1. **Opt in.** The game chooses this behaviour for a recording or playback. Otherwise [REQ-INPUT-013](REQ-INPUT-013.md) through [REQ-INPUT-017](REQ-INPUT-017.md) hold unchanged, including consecutive frames, file contents and ending. Old recordings play as before. Ordinary playback refuses a recording requiring waits before delivering any input.

   For opted-in runs, the recording and playback frames of REQ-INPUT-013 to 017 count game steps only. Their ordinary report order, step length, pacing, progress, end and restoration rules apply to those steps. The additional file data, waiting frames, boundary cleanup and interruption rules below apply only in this mode.
2. **Where to wait.** A game step is a frame that takes recorded or recordable input, including a menu action or a frame with no reports. The game identifies a load before the next step's input is taken, even for an already ready destination. The initiating step finishes normally. A wait can also precede step zero. Several prerequisites of the same step count as one wait until all are ready. Each wait identifies its destination and occurrence in this run. Only readiness for that occurrence releases it. A late result from another load, a partial scene or a previous visit to the same destination cannot do so.
3. **What survives a file.** Keep the fixed step, count of game steps and ordered reports with their step numbers as in [REQ-INPUT-014](REQ-INPUT-014.md), plus the opt-in meaning and ordered waits, each naming the next step and a stable destination and occurrence. Keep no elapsed load times, loading frames, device-specific handles or loading-screen reports. Empty game steps count. Reading and writing preserve the same data and produce the same text. Reject unknown versions, missing identities, duplicate or out-of-order waits and positions outside the recording with a reason before playback. A wait needs a following step. A trailing wait at the step count is invalid, including a wait at zero in an empty recording.
4. **During a wait.** In both recording and playback:
   - The app continues updating, serving the load, drawing and processing resize. For each waiting frame the game clock supplies zero duration, `Time::delta` is zero, elapsed game time stays fixed and `FixedStep` runs zero times. Gameplay physics, timers and actions stay still. There is no catch-up. The loading view may use wall time for presentation alone. REQ-INPUT-013 criterion 7 imposes no recording delay on waiting frames.
   - Recording appends nothing. During playback `frame_count` counts all recorded game steps and `frames_played` counts those delivered. Both stay fixed, `is_playing` stays true and `has_ended` stays false.
   - Unlike ordinary playback under REQ-INPUT-015 criterion 3, the loading view alone can receive live input during the wait, including a fresh Enter or click for Quit where offered. It cannot reach gameplay, alter the recording or queue an action for the destination. Cancellation takes precedence over readiness in the same waiting frame.
5. **At the boundary.** Clear held keys and buttons and cancel touches once at every wait, including one with no delay. This cleanup triggers no gameplay action. During recording suppress repeats and the matching physical release of an already held control, including one pressed while waiting, until it is up. Only a fresh press can act. During playback the boundary itself establishes neutral controls, so no recorded release is needed. A release alone cannot activate a destination control. Discard pointer motion, wheel changes and transient presses from the wait. Apply the same rule while recording and playing. Input delivered to the first ready step follows the focus and capture rules of [REQ-INPUT-018](REQ-INPUT-018.md) when recorded. Replay uses those recorded reports.
6. **Resume.** Readiness established during a loading frame takes effect before input in the next frame. If already ready at the boundary, take the next step immediately. No recorded step is skipped, stretched, repeated or combined. Each has the recording's delta and exactly one fixed step. Progress advances once, including on an empty step. Normal end is visible to systems in the last step. A zero-step recording without waits ends on the first frame.
7. **Interruption.** Fail playback on a missing, unexpected or mismatched wait, failed load or cancellation. Report the next step, destination where known and reason. A game can stop a pending wait even if the read never returns. Stop or failure consumes no further reports and cannot signal successful completion. A failed or cancelled load ends recording immediately, even if the game offers Retry or Main menu. That recording, or one stopped between a wait request and its following step, is incomplete. Its trailing wait fails criterion 3, so it cannot be replayed as a successful run. On end, stop or failure restore the previous clock, fixed step and input source by the next frame, release remaining controls once and ignore stale completions.
8. **Same run.** With the same starting state, fixed step, game and ordered game-step reports, changing only how many frames each wait lasts gives identical recording data. Loading-view activity and partial spawns cannot change destination gameplay IDs or spawn order. Unrelated asynchronous work, such as streamed world cells ([REQ-SCENE-039](../scene/REQ-SCENE-039.md)) and asset loads, is outside the bit-for-bit guarantee. If it affects the compared state it must be covered by a declared wait or held identical in the test. On the same processor kind a deterministic game reaches the same gameplay state bit for bit at each game step in recording and playback. Across processor kinds require identical input steps and the same ordered milestones as in REQ-INPUT-017. Loading-frame counts, presentation and wall time are outside that comparison.

## Verification

Windowless tests with generated reports, a controlled read and an in-memory scene fixture. No GPU, sound device, fetched content or real-time sleeps.

- **1–3.** In `crates/vibe-input/tests/waits.rs`, `req_input_020_file` round-trips two visits to one destination including a wait before step zero, a report-free step and a final release. Check malformed cases and refusal in ordinary mode. Run the existing recording, file and playback suites unchanged.
- **2–6, 8.** In `crates/vibe-engine/tests/recorded_input/arrival.rs`, `req_input_020_arrival` records with 0, 1 and 17 waiting frames and plays every file under all three schedules. Count actual app updates and loading progress while a read is held. Check resize, unrelated completion, partial availability and a return visit. Compare files, input traces, progress, clock deltas, fixed-step counts, gameplay time, spawn order, IDs, poses and velocities. Count updates during waits separately from game steps. Require Start once, no movement while waiting, then a jump on the first destination step and landing in order. Verify against expected steps as well as against each other.
- **4–7.** The `req_input_020_controls` tests in `crates/vibe-input/tests/waits.rs` hold a key, button and touch across the boundary, release during and after a wait in separate runs, inject live motion and focus changes, then press again. Count edges and actions. Test a fresh loading-view cancellation by key and by click, including on the frame that becomes ready. Check an empty file, stop, failure, cancellation, stale completion and each mismatch, including a withheld read stopped by the game. Check that interrupted recordings cannot be played. In `crates/vibe-input/tests/recording_file.rs`, `req_input_020_a_failed_last_load_refuses_to_write` and `req_input_020_a_failed_middle_load_refuses_to_write` check that writing names the incomplete load in its error, creates no file and preserves an existing readable recording. Check cleanup and the first ordinary frame with a different previous clock and step.
- **8, across processors.** Play the same fixture file on ARM and x86. Compare ordered milestones and step-indexed reports. Repeat with the actual standalone demo under #913. A test that simply stops updating the app cannot establish the waiting behaviour.

The file and public interface follow [ADR-0150](../../decisions/ADR-0150-input-across-loads.md). Cross-processor and standalone verification remain outstanding.

## Notes

Criterion 8 leaves asset loads outside the bit-for-bit guarantee. One way in which they changed a run is closed: when the assets of an entity arrive, the engine changes a mark on the entity, which moved it within the ECS and changed the order in which the physics made its bodies. A step of the physics no longer depends on that ([REQ-PHYS-035](../physics/REQ-PHYS-035.md)).

A game could pause playback on its own and leave the file alone. Then a missed or different load could silently send actions to the wrong scene. Storing waits lets playback reject that divergence even when a load finishes immediately. It costs file versioning, validation and explicit refusal by an incompatible player.

A separate mode keeps uninterrupted replay simple for games and existing fixtures such as the Courtyard. Amending every recording to require load identities would burden those users. REQ-INPUT-013 to 017 cross-reference the exceptions for this mode. Design review must reconcile [ADR-0031](../../decisions/ADR-0031-recorded-input.md), the public interface, file compatibility and ownership of gameplay time versus loading updates. The game decides when a destination can accept input. The demo's scene changes and loading controls belong to #909. This proposal selects no scene loader or file layout.
