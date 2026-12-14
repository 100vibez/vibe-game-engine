# REQ-EDITOR-123: The Inspector searches the properties of the selection

| Field | Value |
|---|---|
| ID | REQ-EDITOR-123 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #666; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

When the selection has more than one section, the Inspector SHALL have a search field that shows only the rows whose name has the text searched, and every row of a section whose name has it.

## Rationale

A material has nineteen rows and a light a dozen; finding one by reading is slow. The design puts a search of properties in the header of the pane.

## Acceptance criteria

1. The field is under the header of the selection, with the search icon and the hint "Search properties".
2. A row is shown when every word searched is in its name, in any case.
3. A section whose name has the text shows all its rows; a section with no row shown is hidden.
4. Escape in the field clears it. An empty search shows everything.

## Verification

| Criterion | Test |
|---|---|
| 2, 3 | `req_editor_123_the_search_shows_the_rows_that_match` in `crates/vibe-editor/tests/inspector/grid.rs`; `req_editor_123_every_word_searched_is_in_the_name` in `crates/vibe-editor/src/shell/inspector/row.rs` |
| 1, 4 | Inspection |
