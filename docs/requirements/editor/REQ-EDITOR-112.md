# REQ-EDITOR-112: The Hierarchy has a search that filters the rows

| Field | Value |
|---|---|
| ID | REQ-EDITOR-112 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

The header of the Hierarchy SHALL have a search field that shows only the entities whose name holds the search, with their ancestors, and SHALL say so when no entity matches.

## Rationale

A scene of fifty entities fills more than the pane; finding one by scrolling is slow (issue #665; design page, "Hierarchy").

## Acceptance criteria

1. The field has a magnifying glass, the placeholder "Search entities", and a button that clears it while it holds text; Escape in the field clears it too.
2. An entity is shown when its name holds the search, ignoring case; its ancestors are shown too, dimmed, so that its place in the tree can be seen; other entities are not shown.
3. While searching, collapsed entities do not hide matches, and the part of the name that matches is in the semibold weight.
4. When no entity matches, the pane says “Nothing matches “…”” with a link “Clear the search” that clears it.
5. Ctrl + F (Cmd + F on macOS) gives the field the focus while the pane has the focus or the pointer is over it.

## Verification

Unit tests `req_editor_112_*` in `crates/vibe-editor/src/shell/hierarchy/rows.rs` and tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/search.rs`, named `req_editor_112_*`.
