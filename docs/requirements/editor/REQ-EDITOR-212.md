# REQ-EDITOR-212: Dialogs have the buttons of the theme and one primary action

| Field | Value |
|---|---|
| ID | REQ-EDITOR-212 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Design language"; ADR-0136 |
| Crates | `vibe-editor` |

## Requirement

The questions that the editor asks in a dialog SHALL have the frame, the title and the buttons of the theme, with the action the dialog is for as its one primary button.

## Rationale

The question about unsaved changes and the one about an autosaved copy were egui's modal with egui's buttons, all alike and at the left: nothing showed which answer the dialog expects, and Don't Save stood between Save and Cancel.

## Acceptance criteria

1. A dialog is `bg.raised` with an outline of `line.strong`, the corners of windows (8 points) and the shadow of dialogs; its title is in heading type after an icon of its kind.
2. Its buttons are 28 points high and at least 84 points wide, in a row at its right. The primary button is filled with `accent.fill`, takes an outline of `accent` under the pointer and is darker while pressed, its text at 4.5:1 or more in each state; the others are raised like any button.
3. The question about unsaved changes has Save as its primary button and Cancel at its left; Don't Save is at the left edge. The question about an autosaved copy has Recover as its primary button and Discard at its left.

## Verification

| Criterion | Test |
|---|---|
| 2 | `req_editor_212_the_primary_button_keeps_its_contrast` in `crates/vibe-editor/tests/theme_widgets.rs`; the snapshot `tests/snapshots/theme_widgets.png` |
| 1, 3 | The snapshot `tests/snapshots/unsaved_changes.png` in `crates/vibe-editor/tests/dialogs.rs`, and screenshots of the editor |

## Notes

The project browser and New Project are being redrawn by issue #792, which uses these buttons.
