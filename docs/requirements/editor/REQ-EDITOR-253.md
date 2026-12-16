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

While a game plays in the Viewport, the Viewport SHALL show at its top a pill that says whether the game or the editor has the input, with the release keys, which give the input to the other; while the editor has it, a click on the pill gives the input to the game.

## Rationale

The same click or key does different things depending on who has the input; a user who does not know which has it cannot tell why a key does nothing in the game or in the editor. A user who does not know the release keys cannot get the pointer back from a game that holds it.

## Acceptance criteria

1. While the game has the input, the pill shows the game controller icon in the play colour, "The game has the input", the release keys in a key cap, and "gives it back".
2. While the editor has the input, it shows the pointer icon, "The editor has the input", the release keys in a key cap and "or a click here gives it to the game"; it is lighter under the pointer, and a click on it gives the input to the game.
3. The pill is at the top centre of the Viewport, over the picture, in the colours of the theme; its texts are labels that assistive tools read.
4. With the statistics on, they show the frames of the game and of the editor per second, the size of the Viewport and the GPU.

## Verification

`req_editor_251_252_the_input_goes_to_the_game_and_back_with_the_release_keys` in `crates/vibe-editor/tests/play_game/viewport.rs` finds the labels of both states, and `req_editor_273_the_viewport_picks_and_drags_the_gizmo_over_the_game` in `crates/vibe-editor/tests/play_game/game_tools.rs` clicks the pill; the look is judged by eye on screenshots of the editor playing the demo, in both states.
