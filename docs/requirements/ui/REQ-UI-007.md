# REQ-UI-007: A HUD and a prompt that a game writes in every frame cost only what changed

| Field | Value |
|---|---|
| ID | REQ-UI-007 |
| Area | UI |
| Priority | Medium |
| Status | Verified |
| Source | Issue #579; [ADR-0029](../../decisions/ADR-0029-game-ui.md) |
| Crates | `vibe-engine` |

## Requirement

A text on the screen and a menu of labels that a game writes in every frame SHALL cost no layout and no upload in the frames in which their text stays the same.

## Rationale

The simplest code of a game writes the score and the prompt in every frame, whether they changed or not. That marks the components as changed. The cost must follow the text, not the writes.

## Acceptance criteria

1. A `TextOnScreen` and a menu with a label, written in every frame with the same text, are not laid out again, no glyph is drawn into the atlas again, and the boxes are not sent again.
2. When the text of one of them changes, only that text is laid out.
3. A menu of labels only, such as a prompt, takes no input and does not ask for the cursor.

## Verification

| Criterion | Tests |
|---|---|
| 1, 2 | `crates/vibe-engine/src/render/text/tests.rs`: `req_ui_007_a_prompt_written_in_each_frame_with_the_same_text_costs_nothing` |
| 3 | `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_004_a_menu_wants_the_cursor_while_it_takes_input`. `crates/vibe-engine/src/ui/tests.rs`: `req_ui_003_a_menu_without_buttons_does_not_react` |

## Notes

Depends on REQ-TEXT-004 and REQ-TEXT-005.
