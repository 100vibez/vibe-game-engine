# REQ-DEMO-005: The demo keeps drawing while the next scene loads

| Field | Value |
|---|---|
| ID | REQ-DEMO-005 |
| Area | Demo |
| Priority | High |
| Status | Implemented |
| Source | [Issue #909](https://github.com/100vibez/vibe-game-engine/issues/909), demo milestone M3 |
| Crates | `vibe-demo`, `vibe-engine`, `vibe-scene` |

## Requirement

The demo SHALL load every scene change in the background while keeping the
window responsive and meeting the transition frame budget below.

## Rationale

`demo/game/src/exit.rs` calls `Scenes::change_to` when the player enters an exit.
A single long frame can freeze the picture even when the average frame rate
is high. A [technical postmortem of a shipped streaming game](https://www.dailymotion.com/video/xaburj2)
uses a 30 Hz frame budget at 01:59 and 02:29. We propose one such interval
as a ceiling on the M5. This is a proposed target. The talk did not measure
the demo or an M5 transition. The [M5 benchmark](https://github.com/100vibez/vibe-game-engine/blob/7e714a4800ef9f53d08963861cadbad728b6912f/devlog/status/rendering.md#L106-L115)
reports steady rendering averages at this resolution. It does not bound stalls.

## Acceptance criteria

1. Load every change in the background. The frame thread never waits for a
   destination read. Cover Start, each exit, Restart level and Main menu from
   every level in both the unpacked project and standalone build. Include
   changes after a direct start, including a [`VIBE_START_SCENE` override](../assets/REQ-ASSET-023.md).
   Restart restores the initial state of the current level with the same IDs.
   For an override use the level as supplied at launch.
2. While loading, show a responsive loading view with a free cursor and
   Quit selectable by Enter or a left click. Freeze outgoing gameplay. Draw no
   partial destination. Its camera, physics, puzzles and exits cannot affect
   play. Hand over once when the complete destination is ready. Never show
   both levels together or a blank frame.
3. Accept only one change at a time. While it is pending ignore Escape,
   pause, Resume, Restart level, Main menu, repeated Start and exit contacts.
   Do not queue them or pass input used by the loading view to the destination.
   Quit cancels the change and ends the game without waiting for a stalled
   read. A failed change names the destination and reason and offers Retry,
   Main menu and Quit. Retry targets the failed request. A failed return to
   Menu still permits retry or quit. On cancellation or failure discard
   partial state and late results and release the reader and its resources.
4. On an Apple M5, no raw wall-clock frame interval in the protocol below
   exceeds 1/30 second. Check integer nanoseconds before rounding. Report
   every excess as a finding, even one close to two display refresh periods.

## Verification

### Route tests (1–3)

Plan `req_demo_005_routes` in `demo/game/tests/transitions.rs`. Exercise Menu to
Courtyard, Courtyard to Room, restart and return to Menu from both levels.
Repeat applicable routes after direct starts, including an override with a
distinct initial pose. Run with and without packs. Add the Archive (#911),
Tower (#912), final switch and return from End (#913) as those routes ship.
Level authors supply destinations. The demo owns the common change behaviour.

- For each route hold the destination read behind a barrier with a timeout.
  Verify a separate reader and at least three more presented frames that
  respond to input before release. Press Quit and drag off it to cancel
  the click, checking the pressed state. Delay the final unit and an essential
  visible asset independently. Inspect pictures and active camera, physics,
  puzzle, player and exit counts until handover. Check that the first playable
  frame has the expected level, pose, timer and puzzle state.
- Try each ignored command in criterion 3 and duplicate exit contacts.
  Check one request, no extra handover and no delayed movement or action.
  Interrupt a stalled load with Quit by keyboard and mouse separately.
  Inject a missing file and a late failure after partial work. Verify the
  message, retry after repair, return to Menu and quit on separate runs.
  Release the barrier after cancellation and check that no late completion
  changes the scene and no reader or partial entity survives cleanup.

### Manual M5 trace (4)

Use a quiet Apple M5, full content, release builds, Metal, project settings,
1920×1080 and FIFO on a fixed 60 Hz display with variable refresh disabled.
Use an unpacked project and a relocated File > Build output. Run each route
above three times from a fresh process in each mode and again warm in each
process. Record cache state. Keep first-use results. Use normal loads without
test delays, artificial faults or deliberate cancellation.

1. In the instrumented build capture monotonic nanoseconds at frame entry,
   immediately before and immediately after each window `queue.present` in
   `crates/vibe-engine/src/render/setup.rs`. Buffer frame IDs, route, request,
   readiness, asset arrival and timestamps in memory. Flush after the run.
   These are application timestamps, not physical scanout times.
2. Count every interval between consecutive returns from presentation from
   the last return before the triggering input or contact through 60 frames
   after the later of playable handover and last visible asset arrival.
   Include the request, all intermediate frames, presentation waits and stalls.
   Exclude process launch and quit. A skipped draw still lengthens the next
   interval. A missing trace record or incomplete route invalidates the run.
3. For context measure the median period T of 600 consecutive steady display
   refresh timestamps from the display link before each run. Report refresh
   jitter and the observed rate. Separately report frame entry to present call and present wait time.
   A two-period interval can straddle the budget because of jitter. Do not
   infer a missed refresh from application times alone or subtract jitter
   from the raw interval. The test is `3 × interval_ns <= 1,000,000,000`.
4. Keep the trace and capture instructions under `devlog/measurements/` with
   revision, OS, power, thermal state, display, T and input recording. Report
   each route's raw maximum and every excess with frame ID and trace, plus
   total time to readiness separately. Retain failed runs.

## Notes

[REQ-SCENE-045](../scene/REQ-SCENE-045.md) criterion 3 allows destination units
to appear beside the old scene. Criterion 8 rejects live IDs, including on
restart or when the title view shares Courtyard IDs. Criterion 10 uses a
synchronous fallback for documents and unpacked scenes. The override itself
comes from disk even in a packed game. Calling the background API alone
cannot meet this proposal.

Before implementation, obtain accepted engine requirements and a G3 design
for off-thread unpacked and document loading, isolation until handover,
identity-safe replacement, cancellation and cleanup where existing behaviour
falls short. Include test barriers and frame tracing in design review. This
proposal changes no engine guarantee. The full recording and End belong to #913.
