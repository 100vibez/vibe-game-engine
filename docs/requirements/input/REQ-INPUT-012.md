# REQ-INPUT-012: Bindings are read from a file, and the game's stay when the file is missing or bad

| Field | Value |
|---|---|
| ID | REQ-INPUT-012 |
| Area | Input |
| Priority | Medium |
| Status | Verified |
| Source | Issue #564; item G5 of `devlog/roadmap/demo-game.md` (tracker #558); [ADR-0024](../../decisions/ADR-0024-actions-with-a-value.md) |
| Crates | `vibe-input` |

## Requirement

A game SHALL be able to take the bindings of its actions from a file over its own, and SHALL keep its own, with the reason in the log, when the file is missing or is not a file of bindings.

## Rationale

Before #564 the bindings were in the code of the game. A player could not change a key, the sensitivity of the mouse or the direction of its y. One engine that was looked at saves the bindings that a player changed as JSON over the defaults of the game; another keeps them in its project settings.

## Acceptance criteria

1. Actions that are written to a file and read again are the same, and the same actions give the same text.
2. The file is JSON. It names each action, key and mouse button by its name, and each kind of binding by its name in snake case.
3. Each action that the file names gets the bindings of the file; each other action keeps those of the game.
4. A missing file changes no action, and writes a line of information to the log that names the file.
5. A file that is not a file of bindings, such as an empty file, broken JSON, an unknown key, an unknown field or a binding without a field it needs, changes no action, and writes a warning to the log that names the file and says why. The reason names the line and the column.
6. The function returns the reason too, so that a game can show it.

## Verification

Unit tests in `crates/vibe-input/src/bindings_file.rs`, and tests in `crates/vibe-input/tests/bindings_file.rs` that read and write files and keep the lines of the log:

| Criterion | Test |
|---|---|
| 1 | `req_input_012_actions_written_and_read_again_are_the_same`; `req_input_012_a_written_file_is_read_back_as_the_same_actions` |
| 2 | `req_input_012_the_file_names_actions_keys_and_buttons_by_name` compares the whole text; `req_input_012_a_mouse_motion_without_invert_y_is_not_inverted` |
| 3 | `req_input_012_a_file_replaces_the_actions_it_names_and_keeps_the_others` |
| 4, 6 | `req_input_012_a_missing_file_keeps_the_bindings_of_the_game_and_says_so` |
| 5, 6 | `req_input_012_a_bad_file_keeps_the_bindings_of_the_game_and_warns_why`; `req_input_012_a_text_that_is_not_a_file_of_bindings_is_refused`, with ten texts |

## Notes

**As built (#564).** `InputActions::apply_file(path)` reads the file over the actions that are there, and returns `BindingsError`: `Missing`, `Io` or `Invalid`. `InputActions::write_file`, `to_json` and `from_json` write and read the same form:

```json
{
  "actions": {
    "Jump": [{ "key": "Space" }, "touch"],
    "Look": [{ "mouse_motion": { "sensitivity": 0.002, "invert_y": false } }],
    "Move": [{ "vector": { "up": "W", "down": "S", "left": "A", "right": "D" } }],
    "Use": [{ "key": "E" }, { "mouse_button": "Left" }]
  }
}
```

JSON follows rule 1 of [ADR-0017](../../decisions/ADR-0017-file-formats.md): the game and later a menu of the game write the file. The game names the file and where it is; the engine gives it no ending of its own. A file is read whole or not at all: one bad binding leaves every action as the game set it.
