# REQ-EDITOR-251: While the game in the Viewport has the input, the editor sends its keys and pointer to the game and keeps them from the editor

| Field | Value |
|---|---|
| ID | REQ-EDITOR-251 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #859; ADR-0076, decision 2.1 |
| Crates | `vibe-editor` |

## Requirement

While a game plays in the Viewport and has the input, subject to the handoff rules of REQ-EDITOR-252 and the button exception in REQ-EDITOR-295 criterion 6, the editor SHALL send the keys, the buttons, the pointer’s place in the game picture, the wheel and the motion of the mouse to the game as the engine's input reports, SHALL keep the keys and the text from its own shortcuts and fields, and SHALL hide the pointer and hold it in place while the game holds it.

## Rationale

A game without a window cannot read the system's input (ADR-0076); the editor reads it and sends it on. A key of the game that also reached the editor would run the editor's shortcuts while the user plays, such as W choosing the move tool or Delete deleting an entity. A game that turns its camera with the mouse holds the pointer (`CursorGrab`, REQ-INPUT-011): in the Viewport it must be hidden and held as in the game's own window.

## Acceptance criteria

1. While the game has the input, a key that goes down or up (except handoff keys under REQ-EDITOR-252) is sent to the game once, by its place on the keyboard (repeats are not sent), and neither the key nor its text reaches the editor.
2. Send modifiers (Shift, Control, Alt, Command) as the left key of each on press and release. A modifier may already be down in the game when the shortcut completes. For example, if the game received Shift before Shift+F1, send its release once before focus loss (REQ-EDITOR-252 criterion 2). Consume the completing F1 press. Do not send a second Shift release or forward held modifiers on return to the game.
3. Send pointer positions in pixels of the displayed frame. On each axis subtract the current picture’s top left coordinate in points, then multiply by the displayed pixel extent divided by the current picture extent in points. During resize use the old frame’s dimensions until the new frame is shown. Send `PointerEntered` and `PointerLeft` at the picture boundary, including the edge shared with the strip. Send the wheel only over the picture and mouse motion as `RawMotion`. A drag begun in the picture still delivers its button release over the strip. If input changes hands first, release once at handoff (REQ-EDITOR-252). After a camera switch, hold back button presses and their releases until the current game view is shown (REQ-EDITOR-295 criterion 6).
4. The pointer still works for the rest of the editor, so that a press outside the picture is seen (REQ-EDITOR-252).
5. While the editor has the input, nothing is sent to the game.
6. While the game has the input and says that it holds the pointer, the pointer is hidden and locked in place (kept in the window where the system cannot lock it); it is shown and freed when the game lets it go or the editor takes the input.

## Verification

For the strip, see the handoff and resize checks in [REQ-EDITOR-278](REQ-EDITOR-278.md#verification).

Unit tests in `crates/vibe-editor/src/shell/play_input/tests.rs` and `crates/vibe-editor/src/shell/play_input/keys.rs`, named `req_editor_251_*` (criteria 1 to 5), and `req_editor_251_252_the_input_goes_to_the_game_and_back_with_the_release_keys` in `crates/vibe-editor/tests/play_game/viewport.rs`, where a game gets a key. Criterion 6 is checked by inspection of `PlayInput::hold_pointer` (`crates/vibe-editor/src/shell/play_input.rs`) and `Gpu::follow_commands` (`crates/vibe-editor/src/window/gpu.rs`); it is to be checked by hand in the editor with the demo, whose player holds the pointer after a click into the Viewport.
