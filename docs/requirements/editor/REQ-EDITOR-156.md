# REQ-EDITOR-156: The status bar shows the last message of the Console at its left

| Field | Value |
|---|---|
| ID | REQ-EDITOR-156 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #669; `docs/editor/design.md`, "Notifications and progress"; `docs/decisions/ADR-0070-tasks-in-the-status-bar-and-toasts.md` |
| Crates | `vibe-editor` |

## Requirement

The status bar SHALL show at its left the last message of the Console with the icon of its level, never a line of the program of a task that runs and never an absolute path, and a click on it SHALL bring the Console to the front.

## Rationale

The Console is often behind the Assets tab, and a message said there goes unseen (`docs/editor/design.md`, "Layout").

## Acceptance criteria

1. The status bar is 26 points high in `bg.base`, its text Small; at its left the first line of the last entry of the Console, runs of spaces made one, in `text.secondary`, after the filled icon of its level (information in `text.secondary`, a warning in `state.warning`, an error in `state.error`), cut with an ellipsis before the right side.
2. While a task of the program of the game runs, the lines that its program writes (`game: …`, such as Cargo's `Compiling` lines) are passed over: the task shows that progress already. The message is the last one before them, or there is none.
3. A path in the folder of the open project is shown from that folder (`Content/Scenes/Courtyard.vscene`); any other absolute path keeps its first part and its last two, with an ellipsis between (`/Users/…/crates/vibe-ecs`). The tooltip gives the whole entry.
4. Its accessible name is "Last message" and its value the text shown.
5. A click brings the Console to the front.
6. The right side is, from the left: the tasks (REQ-EDITOR-150), the selection, the number of entities, the camera (REQ-EDITOR-047), and the bell (REQ-EDITOR-154), with a line of `line.strong` 12 points high between each two of them.

## Verification

`req_editor_156_the_last_message_is_at_the_left_and_shows_the_console` in `crates/vibe-editor/tests/notifications.rs`; unit tests `req_editor_156_*` in `crates/vibe-editor/src/shell/status_message.rs` for criteria 2 and 3; `req_editor_086_the_play_button_says_that_the_game_starts` in `crates/vibe-editor/tests/play_game/progress.rs` for criterion 2 during a Play. The look is checked by inspection of the snapshots of the whole window, for example `default_layout.png`.
