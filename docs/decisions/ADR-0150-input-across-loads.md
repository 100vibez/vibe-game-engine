# ADR-0150: Record game steps across a load

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1208) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-INPUT-020](../requirements/input/REQ-INPUT-020.md), issue #1185 |

## Context

[ADR-0031](ADR-0031-recorded-input.md) gives every frame of a recording one fixed step. A read can take different numbers of updates on two runs. A jump on the first step of a new level must reach that level even if the read took longer.

## Options considered

- Record empty frames during the read. A slower read still loses the jump.
- Pause the app. A scene placed over several updates would never finish loading.
- Let a game pause its input without a record of where it paused. A different destination could silently receive the jump.
- Record each boundary and check it before taking the next step. This needs a new file version and the game's help to identify the destination.

## Decision

Keep the existing mode. Add the last option through `InputRecorder::start_with_loads` and `InputPlayer::play_with_loads`. Their `loads()` gives access to `InputLoads`. The game calls `request` once before the destination step. It keeps the returned `InputVisit` with that work, calls `ready` when all prerequisites are met or `fail` to interrupt. A visit belongs to one request in memory. Results for other visits have no effect.

Version 2 adds `"version": 2` and a required `waits` array to the ordinary JSON object. A wait such as `{"step":3,"destination":"camp","occurrence":0}` precedes step 3. Occurrences count from zero over all destinations in order. The player checks the step, name and occurrence even on a cache hit. The ordinary reader of ADR-0031 rejects unknown fields. The new reader accepts the old files. Each player entry point refuses the other mode.

The input phase checks the wait before the clock runs. Set the frame length to zero while waiting. Save the previous fixed clock including its fraction of a step. Keep updates and drawing running. The game gates its own update logic on `loading_input()` and keeps presentation separate from gameplay spawns.

The input plugin installs `InputRoute` in the core window gate. Both this resource and `CursorGrab::note` are hidden interfaces between the two crates. While waiting, the plugin passes reports directly to the cursor so that focus loss and the release key still free it without sending events to gameplay. This callback takes live reports after focus and capture checks but before playback would drop them. It keeps them separate until the input phase knows who can receive them. A resize always goes through. The loading view reads its own reports. Gameplay sees only game steps. Clear the gameplay controls at the boundary without emitting release actions. Track physical downs separately until released.

## Consequences and verification

An interrupted recording keeps its last wait with no following step. Both reading and playing it fail. The game must check `failure()` as well as successful completion. The engine cannot infer when all gameplay prerequisites are ready. External reports must enter through `InputGate`, including in a windowless runner.

The file, controls and arrival tests linked from REQ-INPUT-020 check interruptions, stale results, different read delays, zero-duration updates and game-step traces. The game owns its scene choices and loading interface.
