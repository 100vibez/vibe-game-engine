# REQ-EDITOR-211: Check boxes are check boxes of the theme

| Field | Value |
|---|---|
| ID | REQ-EDITOR-211 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Inspector"; ADR-0080 |
| Crates | `vibe-editor` |

## Requirement

Every check box of the editor SHALL be the check box of the theme: a box of 14 points, inset when off, filled with `accent.fill` and a tick when on, with a bar when the selected entities differ.

## Rationale

The Inspector drew such a box, but Project Settings and the menus of the viewport used egui's own: a grey square with a thin tick, unlike the one beside it.

## Acceptance criteria

1. No source file of the shell outside the theme uses egui's check box.
2. Off: `bg.input` with an outline of `line.strong` (`text.secondary` under the pointer). On: `accent.fill` (`accent` under the pointer) with a tick of `text.primary`. Mixed: a bar. Disabled: `text.disabled`.
3. A check box with a text turns over when the text is clicked too.
4. For assistive technology it is a check box with its name, ticked or not, and neither when mixed.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_210_no_pane_uses_egui_s_combo_box_or_check_box` in `crates/vibe-editor/tests/theme_widgets.rs` |
| 2 | The snapshot `tests/snapshots/theme_widgets.png`, `req_editor_211_check_boxes_turn_over_by_their_text` in `crates/vibe-editor/tests/theme_widgets.rs` |
| 3, 4 | `req_editor_211_check_boxes_turn_over_by_their_text`; `req_editor_124_*` in `crates/vibe-editor/tests/inspector/several.rs` |
