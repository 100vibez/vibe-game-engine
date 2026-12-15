# REQ-EDITOR-216: The numbers of the Inspector show two decimals, at the left of their fields

| Field | Value |
|---|---|
| ID | REQ-EDITOR-216 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; issue #855 (second review, item 4); `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show every real number with two decimals and every whole number with none, at the left of its field with room at both of its ends, in every row and every section alike; a number SHALL show fewer decimals only when it does not fit its field with two.

## Rationale

The position of the demo's Gate read "0.0 | 1.5 | -16.25": each field chose its decimals by itself. Then each row chose its own (#793): the second review found Position with two decimals beside Rotation and Scale with one, the numbers of vectors at the right of their fields beside single numbers in the middle of theirs, and "-16.25" touching both ends of its field. A shipped editor shows the numbers of one kind alike in every row, and keeps them off the border of their field.

## Acceptance criteria

1. A real number has two decimals: a position of (0, 1.5, -16.25) is "0.00", "1.50", "-16.25"; a rotation of (0, 0, 0) is "0.00"; a scale of (1, 1, 1) is "1.00"; a friction of 0.5 is "0.50"; a colour's part of 1 is "1.00". A whole number has none: "3".
2. The text of a number is at the left of its field. A field of one number has the room of a text field at its ends (6 points), so that numbers, texts and drop-downs of one column start at one line; the fields of a vector, a colour or a list, which share their row, have 3 points at each end. The letter of an axis is on a strip of 12 points, so that "-16.25" fits the field of a vector in an Inspector of the default width (320 points).
3. A number that does not fit its field with two decimals shows one, and then none. The decimals do not depend on the width otherwise: they are the same in a narrow and in a wide pane while the numbers fit.
4. What is shown is not written back: a typed or a stored value keeps all of its decimals, and a field that is typed into shows the value with all of its decimals (up to 6).

## Verification

| Criterion | Test |
|---|---|
| 1, 3, 4 | `req_editor_216_decimals_of_a_number` and `req_editor_216_a_typed_field_shows_all_decimals` in `crates/vibe-editor/src/shell/inspector/numbers.rs` |
| 1, 3, 4 | `req_editor_216_numbers_show_two_decimals_at_the_left` in `crates/vibe-editor/tests/inspector/transform.rs` |
| 2 | The snapshot `tests/snapshots/inspector_entity.png`, checked by eye |
