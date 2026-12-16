# REQ-EDITOR-268: Restart Scene spawns the scene of the game in the Viewport again

| Field | Value |
|---|---|
| ID | REQ-EDITOR-268 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #923; ADR-0115, step 4; ADR-0120, "Step 4: Restart Scene" |
| Crates | `vibe-editor` |

## Requirement

While Play shows the game in the Viewport, the editor SHALL offer Restart Scene, in the play group of the top bar and with Ctrl+Shift+F5 (Cmd+Shift+F5 on macOS), which sends the game the scene as it is in the editor, so that the game spawns it again in place of the scene of Play (REQ-CORE-025); and SHALL disable it otherwise.

## Rationale

ADR-0115 decided on a command that starts the scene again without a new Play: a new Play takes a second or more to its first picture, and the build before it, while spawning the scene again takes milliseconds. The scene sent is the one in the editor, with the changes made during Play, which Stop keeps (REQ-EDITOR-262): the user who moved a crate in the editor and restarts sees the level from its start, with the crate where he put it. The keys follow those of Play and Stop (REQ-EDITOR-050), which are the debugger's: F5 starts, Shift+F5 stops and Ctrl+Shift+F5 restarts.

## Acceptance criteria

1. Restart Scene is the fourth button of the play group of the top bar, after Stop, with the icon `arrow-counter-clockwise` and the accessible name "Restart Scene"; its tooltip gives its name and shortcut, and, when it cannot act, why.
2. It is enabled while Play shows the game in the Viewport; disabled while editing, and while the game plays in a window of its own, which has no channel.
3. A click on it, or Ctrl+Shift+F5 (Cmd+Shift+F5 on macOS), sends `ToGame::Restart` with the active scene as it is, with the changes made during Play; play mode goes on.
4. A restart does not change the scene, its history or its unsaved state.
5. A restart asked for before the game said hello is sent after the hello, before the edits made after it, and in place of those made before it.

## Verification

| Criterion | Verification |
|---|---|
| 1, 2 | `req_editor_100_*` and `req_editor_101_*` in `crates/vibe-editor/tests/top_bar.rs`; `req_editor_268_restart_scene_acts_only_while_the_game_plays_in_the_viewport` in `crates/vibe-editor/tests/play_game/restart.rs` |
| 3, 4 | `req_editor_268_restart_scene_sends_the_scene_with_the_changes_made_during_play` and `req_editor_268_the_button_of_the_play_group_and_its_key_restart_the_scene` in the same file, with a game that writes what it gets |
| 5 | By inspection of `ViewportGame::send_restart` and `ViewportGame::follow` in `crates/vibe-editor/src/session/viewport_game.rs`, as the edits before the hello (REQ-EDITOR-261) |

The whole is judged with screenshots of the editor playing the demo's Courtyard: the crate pushed by the player, then the scene restarted.
