# REQ-EDITOR-216: The numbers of one row show the same decimals

| Field | Value |
|---|---|
| ID | REQ-EDITOR-216 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The Inspector SHALL show the numbers of a vector or a colour with one count of decimals for the whole row, which depends on the values and not on the width of the fields.

## Rationale

The position of the demo's Gate read "0.0 | 1.5 | -16.25": each field chose its decimals by itself, so the numbers of one row did not line up, and a value looked rounded beside one that was not.

## Acceptance criteria

1. Each number of a row has as many decimals as the number of the row that needs the most, from 1 to 3: (0, 1.5, -16.25) is "0.00", "1.50", "-16.25"; (1, 1, 1) is "1.0", "1.0", "1.0".
2. A single real number shows as many decimals as it needs, from 1 to 3.
3. The decimals are the same in a narrow and in a wide pane.
4. What is shown is not written back: a typed or a stored value keeps all of its decimals.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_editor_216_decimals_of_a_row` in `crates/vibe-editor/src/shell/inspector/fields.rs` |
| 1, 3, 4 | `req_editor_216_a_row_of_numbers_shows_one_count_of_decimals` in `crates/vibe-editor/tests/inspector/transform.rs` |
