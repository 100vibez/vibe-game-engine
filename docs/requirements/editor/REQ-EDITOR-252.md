# REQ-EDITOR-252: The editor and game hand input back and forth during embedded Play

| Field | Value |
|---|---|
| ID | REQ-EDITOR-252 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #859, the maintainer's point; ADR-0076, "Input goes back to the editor"; issue #951, ADR-0130, option 5.1 |
| Crates | `vibe-editor` |

## Requirement

While a game plays in the Viewport, the release keys (Shift+F1 by default, set in preferences), a button press outside the game picture or loss of editor window focus SHALL return input to the editor. The release keys or activation of the input button (REQ-EDITOR-253) SHALL return it to the game.

## Rationale

A game that holds the pointer and takes every key would otherwise leave the user no way back to the editor but to stop it. Shipped editors give a key that the game cannot take for this, and take the input back when the user clicks elsewhere or switches to another program. While the editor has the input, its tools work on the game's picture (REQ-EDITOR-273), so a click in the picture belongs to the editor: the same key that leaves the game takes it again, as an editor gives the view back to the player.

## Acceptance criteria

1. Play gives the input to the game.
2. While the game has the input, the release shortcut gives it back to the editor. Its completing press reaches neither the game nor the editor’s shortcuts. The keys and buttons that the game was told are down are sent as released first, and the game is told that it lost the focus.
3. The release keys are read from `play.release_keys` of the preferences, written as `Shift+F1` or `Ctrl+Alt+G`; keys that cannot be read are Shift+F1. F1 without Shift goes to the game. The Play camera keys (`play.camera_keys`, Shift+F2 by default) must differ from the release keys (REQ-EDITOR-295).
4. A press outside the picture gives input back to the editor, which receives the press. This includes any mouse button in the strip. The gesture cannot give input straight back to the game, even if released on the button or picture.
5. The editor's window losing the focus gives the input back; a loss and a return of the focus in one frame, as a new window has, do not.
6. With editor input, presses in the picture belong to the editor. Only a fresh release shortcut or button activation under [REQ-EDITOR-278](REQ-EDITOR-278.md) criteria 4–5 returns input to the game. Activate with a primary click begun and completed on the button or a fresh Space or Enter press while it has focus. Handoff keys reach neither side as commands. Tell the game it has focus without sending the shortcut modifiers.

## Verification

For the strip, see the handoff checks in [REQ-EDITOR-278](REQ-EDITOR-278.md#verification).

Unit tests `req_editor_252_*` in `crates/vibe-editor/src/shell/play_input/tests.rs` (criteria 2, 4, 5, 6) and `crates/vibe-editor/src/preferences/play.rs` (criterion 3); `req_editor_250_play_starts_the_game_for_the_viewport_with_the_channel` (criterion 1) and `req_editor_251_252_the_input_goes_to_the_game_and_back_with_the_release_keys` in `crates/vibe-editor/tests/play_game/viewport.rs`, which drives the shell with the keys and the clicks and reads what the game got.
