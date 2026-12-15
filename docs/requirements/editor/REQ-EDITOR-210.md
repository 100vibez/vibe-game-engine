# REQ-EDITOR-210: Choices are drop-downs of the theme

| Field | Value |
|---|---|
| ID | REQ-EDITOR-210 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Inspector"; ADR-0080 |
| Crates | `vibe-editor` |

## Requirement

Every list of choices in the editor's panes and windows SHALL be the drop-down of the theme: a box of the height of a field with its value at the left and the caret icon at the right, which opens a list of the choices with the current one ticked.

## Rationale

Project Settings used egui's own combo box: a filled triangle in place of the caret of the icon set, and a box as wide as its text, so that the column of drop-downs had ragged edges. The Inspector had a combo box of its own look; two looks for one control.

## Acceptance criteria

1. No source file of the shell outside the theme uses egui's combo box.
2. The box is a field high, as wide as its caller asks or the rest of the row, filled with `bg.raised` (`bg.hover` under the pointer, `bg.active` while open), outlined with `line.strong`, or the focus ring when it has the keyboard's focus.
3. A value that does not fit is cut with an ellipsis; the caret stays.
4. The open list is at least as wide as the box; each choice is a row of 24 points, `bg.hover` under the pointer; the current choice has a tick in `accent`. A click on a choice chooses it and closes the list.
5. For assistive technology the box is a combo box named by its caller, whose value is the text shown.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_210_no_pane_uses_egui_s_combo_box_or_check_box` in `crates/vibe-editor/tests/theme_widgets.rs` |
| 2, 3, 4 | `req_editor_210_a_drop_down_chooses_and_cuts_its_value` and the snapshot `tests/snapshots/theme_widgets.png` in the same file |
| 5 | `req_editor_096_a_change_in_the_window_is_written_to_the_file` in `crates/vibe-editor/tests/project_settings.rs`, `req_editor_072_*` in `crates/vibe-editor/tests/inspector_physics.rs` |
