# REQ-EDITOR-253: The Viewport shows whether the game or the editor has the input, and how to change it

| Field | Value |
|---|---|
| ID | REQ-EDITOR-253 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #859; ADR-0076, "Input goes back to the editor"; issue #951, ADR-0130 |
| Crates | `vibe-editor` |

## Requirement

While a game plays in the Viewport, the editor SHALL show who has input and how to switch it above the game picture, subject to the space limits of [REQ-EDITOR-278](REQ-EDITOR-278.md).

## Rationale

The same click or key does different things depending on who has the input; a user who does not know which has it cannot tell why a key does nothing in the game or in the editor. A user who does not know the release keys cannot get the pointer back from a game that holds it.

## Acceptance criteria

1. When the game has input, the full pill shows the game controller icon in the play colour, "The game has the input", the release keys in a key cap, and "gives it back".
2. When the editor has input, the full pill shows the pointer icon, "The editor has the input", the release keys in a key cap and "or a click here gives it to the game"; it is lighter under the pointer, and activating it gives input to the game (REQ-EDITOR-252 criterion 6).
3. Centre the pill in the strip above the picture. Follow REQ-EDITOR-278 criteria 1–5 for theme colours, compact and hidden states, accessible text, focus and activation. The game state is a status label and the editor state a button.
4. With the statistics on, they show the frames of the game and of the editor per second, the pixel size sent to the game for the picture and the GPU.

## Verification

For the strip, see the layout and handoff checks in [REQ-EDITOR-278](REQ-EDITOR-278.md#verification).

`req_editor_251_252_the_input_goes_to_the_game_and_back_with_the_release_keys` in `crates/vibe-editor/tests/play_game/viewport.rs` checks the full accessible label and button name, and `req_editor_273_the_viewport_picks_and_drags_the_gizmo_over_the_game` in `crates/vibe-editor/tests/play_game/game_tools.rs` activates the button through the test harness. The `req_editor_278_handoff_*` tests in `viewport/strip.rs` check pointer presses and releases. Judge both states by eye on screenshots of the editor playing the demo.
