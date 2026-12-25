# REQ-CORE-032: A game tells the player when its graphics cannot start

| Field | Value |
|---|---|
| ID | REQ-CORE-032 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #1269 |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

A game whose graphics cannot start SHALL tell the player once what they can do and exit with an error code.

## Rationale

A player launching a game from the desktop may have no terminal. An empty window gives them no way to distinguish a slow start from a graphics card or driver that cannot run the game.

## Acceptance criteria

1. A final startup failure, including the absence of a compatible adapter, ends the game after the current frame with a nonzero exit code. The log records the technical reason once.
2. The game writes two sentences to standard error: “This game could not start its graphics. Update the driver of your graphics card, or try a computer with a newer one.” An interactive standalone desktop game shows the same message in a native dialog titled with its window name after its event loop returns.
3. Automated runs, editor children and sessions without a display can finish without a dialog. A failure in a child ends only that game. The editor remains open.
4. The game waits for a drawable target, including an available native window handle and a positive size. A later lost surface follows the existing recovery path. Updates without a window or an editor frame target can continue.

## Verification

The `req_core_032` tests exercise one final attempt, a pending target becoming ready, and repeated windowless updates. A subprocess test connects a game to a Viewport channel, disables all usable adapters and verifies exit code 1 and one message on stderr. The surface-watch tests exercise recovery after surface loss. Run a desktop game with an unavailable backend to check the diagnostic, dialog and exit code. Repeat in the editor's Viewport to check the child exits and the editor can accept another game.

## Notes

Built with #1271 ([ADR-0171](../../decisions/ADR-0171-graphics-startup-failure.md)). Since #1364 the technical reason of criterion 1 names the graphics APIs that the engine draws with.

Five tests name this requirement: `req_core_032_no_adapter_ends_once`, `req_core_032_waits_for_a_target_then_starts_once` and `req_core_032_headless_updates_keep_running` in `crates/vibe-engine/src/render/setup/startup.rs`, `req_core_032_viewport_child_without_an_adapter_exits_once` in `crates/vibe-engine/src/editor_channel/play/startup_failure.rs`, and `req_core_032_linux_menu_with_journal_stderr_can_show_the_dialog` beside it in `startup_failure/dialog_policy.rs`.

Left for `Verified`: the two runs by a person. #1271 records the dialog on macOS. On Linux it records what the game asked of the dialog helper, with a stand-in for the helper; no real dialog was seen. Windows was not run. The run in the editor's Viewport, where the game ends and the editor accepts another game, is not recorded.
