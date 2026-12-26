# REQ-DEMO-019: Fixed pictures cover the whole demo from Menu to End

| Field | Value |
|---|---|
| ID | REQ-DEMO-019 |
| Area | Demo |
| Priority | High |
| Status | Implemented |
| Source | Issue #913, the check of milestone M3 in #558, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/913#issuecomment-7897065568) |
| Crates | `vibe-demo`, `vibe-engine` |

## Requirement

The demo SHALL compare a reproducible picture of the main menu, each playable level and the ending with a stored picture of the same view and game state.

## Rationale

The recording can finish even when the picture is wrong. The current `demo/game/tests/pictures.rs` draws Courtyard and Room. Its camera placement looks for a Player. The title and credits need the game's own interface and cannot depend on a player being present.

## Acceptance criteria

1. Keep separately named pictures in `demo/game/tests/pictures/` for at least these states:
   - Menu with title, Start and Quit at a fixed point in the opening camera movement.
   - Courtyard with the ledge, plate and gate.
   - Archive at both `archive_rooms` and `archive_lever`, each before power and after the lamps have come on (four pictures under REQ-DEMO-016, #911).
   - Tower at the start and at the summit looking back, following #912.
   - End with thanks, the first credits and the way back to Menu.
2. Use the project's rendering settings and checked fetched content. Fix the scene, camera pose, simulation step, interface focus and visible text position for each view. Two runs from fresh starts with the same inputs must select the same views and states and independently pass criterion 3. Capture the complete scene after its assets are ready. A missing asset, absent interface, wrong puzzle state, skipped view or missing reference fails the check. The Menu and End pictures include their rendered text and controls.
3. For each view draw 30 frames at 640 × 360 with the selected state held fixed. Reduce the last frame to 160 × 90 by averaging each 4 × 4 block of RGB and rounding to bytes. Against the stored image, with channels in [0, 1], the mean absolute difference over all pixels and channels must be below 0.03. Fewer than 2% of pixels may differ by more than 0.1 in any channel. Both tests must pass separately for each view.
4. Save full-size results for inspection and report the view and both differences on a mismatch. A comparison cannot replace a reference. An intended change requires inspecting the old and new pictures, explicitly updating only the named view, reviewing the difference and comparing the whole set again with updates disabled.
5. Inspect the same states in the running release game. Record how to reproduce each capture, including revision, device, render settings, scene, pose or UI state and frame. Check legibility of title and credits, puzzle landmarks, the change in Archive lighting and the view from the Tower. A passing small image alone does not establish these.

## Verification

- **1–4.** Extend `each_level_looks_as_its_kept_picture` in `demo/game/tests/pictures.rs`. Compare the expected list with the views actually drawn. Assert each state's landmarks or controls before capture. Exercise a missing file, a missing view and a wrong state. Test both sides of each comparison limit with synthetic inputs without a GPU.
- **2–4.** On a GPU with fetched content run `cargo test -p vibe-demo --test pictures each_level_looks_as_its_kept_picture -- --ignored` twice with `VIBE_UPDATE_DEMO_PICTURE` unset. Keep the results from `target/demo-pictures/` for each run. Test single-view replacement on a disposable copy. The content-free CI playthrough cannot stand in for these runs.
- **5.** Record the release captures and inspection in the verification PR. Use [REQ-DEMO-001](REQ-DEMO-001.md) for held gameplay views where applicable. For states reached through gameplay, including the powered Archive, replay [REQ-DEMO-018](REQ-DEMO-018.md) through the checkpoint and capture the corresponding view. Do not start that run with the fixed-view option, which suppresses player actions. Use the actual menu and credits at the specified frame. A camera-only render cannot verify them.

## Notes

The sizes and limits are those of `pictures.rs` at `4f6e0145`. `HeadlessRenderer::new` in `crates/vibe-engine/src/render/headless.rs` spawns a scene document. It does not itself run the demo's systems. Reproducing the live interface and powered state, fixing animated views and capturing a pose at a replay checkpoint may require engine work. Review any public API separately before implementation. The checks complement #909's proposed moving title and pause inspections. Keep the Room check until its disposition is agreed under #911. Reuse the Archive views and the two views of [REQ-DEMO-011](REQ-DEMO-011.md). End depends on [REQ-DEMO-017](REQ-DEMO-017.md).

Record M3 on the demo roadmap and #558 only after the actual routes, sound and listening checks (#910), [whole recording and build](REQ-DEMO-018.md) and picture evidence are complete. Build these checks after #909 through #912 and #1185.
