# REQ-EDITOR-252: The release keys, a click outside the Viewport and the loss of the focus give the input back to the editor; a click into the Viewport gives it to the game

| Field | Value |
|---|---|
| ID | REQ-EDITOR-252 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #859, the maintainer's point; ADR-0076, "Input goes back to the editor" |
| Crates | `vibe-editor` |

## Requirement

While a game plays in the Viewport, the release keys (Shift+F1 by default, set in the preferences), a press of a button outside the Viewport and the editor's window losing the focus SHALL give the pointer and the keys back to the editor; a press of a button in the Viewport SHALL give them to the game.

## Rationale

A game that holds the pointer and takes every key would otherwise leave the user no way back to the editor but to stop it. Shipped editors give a key that the game cannot take for this, and take the input back when the user clicks elsewhere or switches to another program; a click into the view gives it to the game again.

## Acceptance criteria

1. Play gives the input to the game.
2. While the game has the input, the release keys give it back to the editor; they reach neither the game nor the editor's shortcuts. The keys and buttons that the game was told are down are sent as released first, and the game is told that it lost the focus.
3. The release keys are read from `play.release_keys` of the preferences, written as `Shift+F1` or `Ctrl+Alt+G`; keys that cannot be read are Shift+F1. F1 without Shift goes to the game.
4. A press outside the Viewport gives the input back, and the editor gets the press.
5. The editor's window losing the focus gives the input back; a loss and a return of the focus in one frame, as a new window has, do not.
6. While the editor has the input, a press in the Viewport gives the input to the game, which is told that it has the focus and gets the press.

## Verification

Unit tests `req_editor_252_*` in `crates/vibe-editor/src/shell/play_input/tests.rs` (criteria 2, 4, 5, 6) and `crates/vibe-editor/src/preferences/play.rs` (criterion 3); `req_editor_250_play_starts_the_game_for_the_viewport_with_the_channel` (criterion 1) and `req_editor_251_252_the_input_goes_to_the_game_and_back_with_the_release_keys` in `crates/vibe-editor/tests/play_game/viewport.rs`, which drives the shell with the keys and the clicks and reads what the game got.
