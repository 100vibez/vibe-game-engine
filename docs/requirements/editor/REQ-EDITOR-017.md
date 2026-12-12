# REQ-EDITOR-017: The Assets pane finds files by name and by type

| Field | Value |
|---|---|
| ID | REQ-EDITOR-017 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #70; issue #47; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

While a search text is entered or a type filter other than All is chosen, the grid of the Assets pane SHALL show the files of the whole content folder that match both, and only those.

## Rationale

A project's files are spread over many folders; searching folder by folder is slow. The old interface has the same search and filters, but its Other filter never matches, because files of an unknown type are not listed (issue #47).

## Acceptance criteria

1. A file matches the search text when its path inside the content folder contains the text, upper and lower case alike.
2. The filters are All, Meshes (`.gltf`, `.glb`), Textures (`.png`, `.jpg`, `.jpeg`), Scenes (a name that ends in `.vscene`, REQ-EDITOR-060) and Other (any other file). Exactly one is chosen, and it is shown selected.
3. The line above the grid says how many files were found, as "2 found in Content". With none, the grid says "No assets match".
4. Clear, shown while there is a search text, empties it; with the filter All the grid shows the chosen folder again.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/assets/main.rs`, and tests of the matching without an interface in `crates/vibe-editor/src/shell/assets/tests.rs`, all named `req_editor_017_*`. That the grid says "No assets match" when no file is found (criterion 3) is checked by `req_editor_017_a_search_that_finds_nothing_says_so` in `crates/vibe-editor/tests/assets/empty_grid.rs`.

## Notes

The old interface highlights the matching part of each name; the grid does not. Search text and filter are kept for the run of the editor and are not saved.
