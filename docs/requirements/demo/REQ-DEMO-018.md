# REQ-DEMO-018: One recording plays the whole demo in CI and in the editor's build

| Field | Value |
|---|---|
| ID | REQ-DEMO-018 |
| Area | Demo |
| Priority | High |
| Status | Verified |
| Source | Issue #913, the check of milestone M3 in #558, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/913#issuecomment-7897065568) |
| Crates | `vibe-demo` |

## Requirement

One recording of player input SHALL play the demo from its main menu through the three levels to End and back to the menu, both in CI without fetched content and in the standalone game made by File > Build.

## Rationale

The existing `demo/game/tests/playthrough.rs` plays the Courtyard into Room. Passing three separate level tests would miss an exit that takes the player to the wrong place. A test of the source project alone cannot establish that the copied program plays the same game.

## Acceptance criteria

1. Keep one versioned input recording made from the acts of a player, with one fixed step per recorded frame. It starts at the project's normal Menu. The same bytes drive both runs. No direct scene starts, replacement levels, teleports, state edits, skipped input or separate recordings joined at run time. A test fails if the recording differs from the acts.
2. Assert complete arrivals and the action causing each departure in this order. A request alone never counts as arrival. Check each puzzle in the running level before its departure.
   - Menu Start enters a fresh Courtyard. Reach the ledge, carry the box, press the plate and open the gate. The player enters the exit and reaches the Archive by the route agreed for #911, including the Room and its exit if it remains a separate scene.
   - In the Archive use the boxes and plates, operate the lever and observe the lamps in the order agreed for #911. Leave by the exit to the Tower.
   - In the Tower build and climb the required stacks, ride the platform and use the summit switch. Reach the real End once. Check thanks and credits, then activate Main menu and regain the working title screen.
3. **Depends on #1185.** Each handover consumes the recorded actions once, in order, even when the background read takes longer. No action meant for the destination is spent on its loading view. Compare milestones by gameplay step within each scene. Record loading waits separately. A failed, missing, repeated or out-of-order transition, a stalled run or input ending before the final Menu fails with the scene, expected milestone and recording position.
4. A non-ignored test in CI runs without a window, graphics or sound device, network or `Content/Fetched`. Two fresh runs in one process on the same processor with the same loading schedule give identical gameplay states at every recorded checkpoint. With changed loading delays or another processor require the same ordered puzzle and exit states. Check expected values independently of agreement between runs.
5. **Depends on #1185.** With fetched content, File > Build in the editor produces a standalone game ([REQ-EDITOR-082](../editor/REQ-EDITOR-082.md)). Run that program from the completed build with its packs, outside the source project, with no loose content or source fallback. Supplying the same recording reproduces all checkpoints and the final Menu. Report the recording digest, build revision, platform, invocation, checkpoint trace and outcome. Starting normally without a recording remains interactive.

## Verification

- **1–4.** Plan `req_demo_018_whole_game` in `demo/game/tests/playthrough.rs` with `recordings/whole_game.json` beside it. Check the step and frame count, every milestone's scene, puzzle states, player contact with each exit, switch and change counts, and end of playback. Fix finite transition and whole-run watchdogs before running. Delay reads at each boundary. Try a missing exit, a wrong destination, a held read that never completes and a truncated recording. Keep the CI run and named result from Full tests. The full recording is distinct from #911's `recordings/archive.json`.
- **5.** Repeat with the release executable produced by the editor and an explicit replay input outside the build. Compare the digest and observed trace against the CI expectations. Include a negative run with the wrong destination in a separate fixture. A unit test of the demo library cannot stand in for the executable.

## Notes

Criterion 4 rests on a physics that repeats on one processor: [REQ-PHYS-035](../physics/REQ-PHYS-035.md).

At `4f6e0145`, `Demo.vproject` starts in Courtyard. The demo's `main.rs` opens a project and runs the game. A standalone replay entry point and observable checkpoints still need design. [REQ-INPUT-015](../input/REQ-INPUT-015.md) advances the recording every playback frame. Criteria 3 and 5 wait for [#1185](https://github.com/100vibez/vibe-game-engine/issues/1185). A test can control when to step an app, but the standalone game needs to keep serving the loading view while reads finish. Resolve playback readiness with #909 before implementation. Use the opt-in mode of [REQ-INPUT-020](../input/REQ-INPUT-020.md). Keep the [REQ-INPUT-017](../input/REQ-INPUT-017.md) criterion 4 Courtyard-to-Room regression and [REQ-DEMO-003](REQ-DEMO-003.md) coverage until explicitly reconciled with the Archive route.

Dependencies are #909 (proposed REQ-DEMO-004/005), #910 (proposed 006–008, including the separate listening check), #911 (Archive, depending on #908's REQ-CORE-028 and the completed #893), #912 (009–011) and [REQ-DEMO-017](REQ-DEMO-017.md). Follow their accepted routes and controls. Build the recording after #909 through #912 and #1185.
