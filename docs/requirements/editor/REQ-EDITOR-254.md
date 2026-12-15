# REQ-EDITOR-254: Text fields centre their text, cut a long text with an ellipsis, and show the focus in the accent

| Field | Value |
|---|---|
| ID | REQ-EDITOR-254 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #855 (second review, item 1); `docs/editor/design.md`, "Interaction rules"; ADR-0109 |
| Crates | `vibe-editor` |

## Requirement

Every text field of the editor SHALL centre its text in the height of the field, SHALL show a text that does not fit cut with an ellipsis while the field does not have the focus, and SHALL outline the field that has the keyboard's focus with the ring of `accent`.

## Rationale

The second review found the value of a text field against its top border, a label beside it lower than the value, a long path cut in the middle of a letter with no ellipsis, and a white outline around the focused field. egui's style of text fields aligns their text at the top and outlines a focused field in the colour of selected text (ADR-0109). A shipped editor shows a field's value on the line of its label, and a path that is too long as its start and its end around an ellipsis.

## Acceptance criteria

1. The text of a text field, and of a number field while it is typed into, is centred in the height of the field: its middle is within 1 point of the field's middle. A label drawn centred in a row of the field's height beside it shares its baseline.
2. A field that has the keyboard's focus is outlined with a ring of `accent`, 2 points wide, and its text does not move when it takes or loses the focus. A field without the focus is outlined with `line.strong`.
3. While a field does not have the focus, a text wider than the field is cut with an ellipsis ("…") so that it fits, at its end, or in its middle for a path (the location of a new project): the start and the end of the path stay. The whole text is in the field, and is given to assistive technology, all the time.
4. While the field has the focus it shows the whole text. A click on a field whose text is cut puts the cursor at the end of the text.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_editor_254_text_is_centred_and_the_focus_ring_is_the_accent` in `crates/vibe-editor/tests/theme_widgets.rs`; the snapshot `tests/snapshots/theme_widgets.png` |
| 3, 4 | `req_editor_254_a_long_text_is_cut_until_the_field_has_the_focus` in the same file; `req_editor_254_a_path_is_cut_in_its_middle` in `crates/vibe-editor/src/shell/theme/text_field.rs` |
