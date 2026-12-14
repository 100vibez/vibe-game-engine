# REQ-EDITOR-017: The Assets pane finds files by name and by type

| Field | Value |
|---|---|
| ID | REQ-EDITOR-017 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #70; issue #47; issue #667; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

While a search text is entered or a filter by kind other than All kinds is chosen, the grid of the Assets pane SHALL show the files of the whole content folder that match both, and only those.

## Rationale

A project's files are spread over many folders; searching folder by folder is slow. The old interface has the same search and filters, but its Other filter never matches, because files of an unknown type are not listed (issue #47).

## Acceptance criteria

1. A file matches the search text when its path inside the content folder contains the text, upper and lower case alike.
2. The filter is a pill with the funnel icon and the name of the filter chosen, which opens a menu of All kinds, Models, Textures, Skies, Sounds, Scenes and Other, each with the icon of its kind (REQ-EDITOR-131). Exactly one is chosen; it is shown selected in the menu, and a pill of a filter other than All kinds is tinted with the accent.
3. The breadcrumbs say "Search results" and how many files were found, as "2 found". With none, the grid shows the empty state of REQ-EDITOR-134.
4. Clear, a button inside the field shown while there is a search text, empties it; with the filter All kinds the grid shows the chosen folder again.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/assets/main.rs`, and tests of the matching without an interface in `crates/vibe-editor/src/shell/assets/tests.rs`, all named `req_editor_017_*`. That the grid says "No assets match" when no file is found (criterion 3) is checked by `req_editor_017_a_search_that_finds_nothing_says_so` in `crates/vibe-editor/tests/assets/empty_grid.rs`.

## Notes

The old interface highlights the matching part of each name; the grid does not. Search text and filter are kept for the run of the editor and are not saved.
