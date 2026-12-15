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

While a game plays in the Viewport and has the input, the editor SHALL send the keys, the buttons, the pointer's place in the Viewport, the wheel and the motion of the mouse to the game as the engine's input reports, SHALL keep the keys and the text from its own shortcuts and fields, and SHALL hide the pointer and hold it in place while the game holds it.

## Rationale

A game without a window cannot read the system's input (ADR-0076); the editor reads it and sends it on. A key of the game that also reached the editor would run the editor's shortcuts while the user plays, such as W choosing the move tool or Delete deleting an entity. A game that turns its camera with the mouse holds the pointer (`CursorGrab`, REQ-INPUT-011): in the Viewport it must be hidden and held as in the game's own window.

## Acceptance criteria

1. While the game has the input, a key that goes down or up is sent to the game once, by its place on the keyboard (repeats are not sent), and neither the key nor its text reaches the editor.
2. The modifiers (Shift, Control, Alt, Command) are sent as the left key of each, when they go down and up.
3. The pointer's place in the Viewport is sent in pixels from its top left corner, with `PointerEntered` and `PointerLeft` when it crosses the edge; the wheel is sent while the pointer is in the Viewport; the motion of the mouse is sent as `RawMotion`.
4. The pointer still works for the rest of the editor, so that a click outside the Viewport is seen (REQ-EDITOR-252).
5. While the editor has the input, nothing is sent to the game.
6. While the game has the input and says that it holds the pointer, the pointer is hidden and locked in place (kept in the window where the system cannot lock it); it is shown and freed when the game lets it go or the editor takes the input.

## Verification

Unit tests in `crates/vibe-editor/src/shell/play_input/tests.rs` and `crates/vibe-editor/src/shell/play_input/keys.rs`, named `req_editor_251_*` (criteria 1 to 5), and `req_editor_251_252_the_input_goes_to_the_game_and_back_with_the_release_keys` in `crates/vibe-editor/tests/play_game/viewport.rs`, where a game gets a key. Criterion 6 is checked by inspection of `PlayInput::hold_pointer` (`crates/vibe-editor/src/shell/play_input.rs`) and `Gpu::follow_commands` (`crates/vibe-editor/src/window/gpu.rs`); it is to be checked by hand in the editor with the demo, whose player holds the pointer after a click into the Viewport.
