# REQ-INPUT-019: A game in the editor's Viewport reads the input that the editor sends, through the same gate as the input of a window

| Field | Value |
|---|---|
| ID | REQ-INPUT-019 |
| Area | Input |
| Priority | High |
| Status | Implemented |
| Source | Issue #859; ADR-0076, decision 2.1; ADR-0103 |
| Crates | `vibe-engine`, `vibe-core` |

## Requirement

A game that the editor plays in its Viewport (REQ-CORE-019) SHALL hand the input that the editor sends over its channel to the world as the window loop hands over the input of its window: as `WindowReport` events, with the keys only while the editor says that the game has the focus and the motion of the mouse only while the game also holds the cursor (REQ-INPUT-018).

## Rationale

A game without a window cannot read the system's input: on macOS and Wayland a program gets keys only for a window that it has. ADR-0076 has the editor send the input of its Viewport to the game instead. Every reader of input in the engine reads `WindowReport` (ADR-0031): the keyboard, the mouse, the actions, the menus and `CursorGrab`. Sent in that form, the input works in the game as from its window, and a recording of input, which holds the devices back (REQ-INPUT-015), holds this input back too.

The editor takes the input back from the game (ADR-0076, "Input goes back to the editor") by saying that the game lost the focus; then no key may count in the game, as for a window that lost the focus.

## Acceptance criteria

1. A key that the editor sends while the game has the focus is pressed in `Keyboard` in the next frame.
2. From the report that the game lost the focus until the report that it got it back, a key that the editor sends is not handed over.
3. The pointer's place and the buttons that the editor sends reach `Mouse`, in pixels from the top left corner of the Viewport.
4. The rules of REQ-INPUT-018 and REQ-INPUT-015 hold for this input: the gate is the one of the window loop, `vibe_core::InputGate`.

## Verification

Unit tests in `crates/vibe-engine/src/editor_channel/tests.rs`, which hand the messages of the editor to the loop of the game and run frames of a `Game`:

| Criterion | Test |
|---|---|
| 1, 2 | `req_input_019_the_keys_of_the_editor_count_only_while_the_game_has_the_focus` |
| 3 | `req_input_019_the_pointer_of_the_editor_moves_the_pointer_of_the_game` |
| 4 | Inspection: `Player::apply` in `crates/vibe-engine/src/editor_channel/play.rs` admits every report through `InputGate::admit`, whose rules are tested by REQ-INPUT-018 and REQ-INPUT-015 |
