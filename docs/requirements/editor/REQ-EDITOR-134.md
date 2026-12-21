# REQ-EDITOR-134: The Assets pane has a folder tree, breadcrumbs that navigate, and empty states that teach

| Field | Value |
|---|---|
| ID | REQ-EDITOR-134 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #667; issue #855 (second review, item 3); `docs/editor/design.md`, "Assets" and "Empty states" |
| Crates | `vibe-editor` |

## Requirement

The Assets pane SHALL show its folders as a tree of full-width rows with folder icons, the path of the folder shown as breadcrumbs that each show their folder when clicked, with the count of what the grid shows, and an empty state that says what to do whenever the grid has nothing to show.

## Rationale

The tree was a column of egui's selectable buttons, and the path above the grid was a line of text ("Content / Textures") that could not be clicked; an empty folder or search showed one grey line in its corner.

## Acceptance criteria

1. Hover and keyboard focus reveal a truncated name in full (REQ-EDITOR-294). A row of the tree is 24 points high over the width of the tree, indented 14 points a level, with a caret when the folder has subfolders, the folder icon in `kind.folder` (open while expanded) and the name, ending in an ellipsis when too long. The folder shown has the fill of `selection` and a bar of 2 points of the accent at its left; a row under the pointer has `bg.hover`. A click on the caret, or a double click on the row, shows or hides the subfolders; a click on the row shows the folder. When the folder shown changes from elsewhere (the grid, the breadcrumbs, an import), the tree expands down to it and scrolls its row into view, to the middle of the tree when it was out of view.
2. Above the grid, one crumb per folder from the content folder down to the folder shown, separated by carets; the last is the folder shown. A click on a crumb shows its folder. The path in words ("Content / Textures") is the accessible name of the breadcrumbs.
3. At the right of the breadcrumbs, the count of what is shown: "1 item", "12 items", or while searching "3 found". While searching, the breadcrumbs are the content folder and "Search results"; a click on the content folder ends the search.
4. A folder with nothing in it shows "This folder is empty" and "Drop files here or Import". A search or filter that finds nothing shows "Nothing matches “…”" with the search text, or "No sounds here" (with the kind) for a filter alone, the hint "Try other words, or another kind." and a link "Clear the search", which empties the search and chooses all kinds. Without a project, the pane shows "No project is open" with a hint.
5. Each empty state is an icon of 28 points in a circle of `bg.raised`, its title in the Heading style and its hint in `text.secondary`, centred in the space of the grid.

## Verification

`req_editor_134_*` in `crates/vibe-editor/tests/assets/views.rs` click crumbs and the link of the empty state, and `req_editor_134_the_tree_reveals_the_folder_shown` checks that the tree shows the row of a folder opened from the grid; `req_editor_016_an_empty_folder_says_so` and `req_editor_017_a_search_that_finds_nothing_says_so` in `crates/vibe-editor/tests/assets/empty_grid.rs` check the texts of criterion 4. The look is judged by eye with screenshots of the real editor.
