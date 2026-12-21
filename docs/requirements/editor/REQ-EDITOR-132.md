# REQ-EDITOR-132: The Assets pane shows tiles of the chosen size, or a list with columns

| Field | Value |
|---|---|
| ID | REQ-EDITOR-132 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #667; `docs/editor/design.md`, "Assets" |
| Crates | `vibe-editor` |

## Requirement

The toolbar of the Assets pane SHALL offer a slider of the size of the tiles and a choice of grid or list, and the list SHALL show each folder and file in a row with the columns Name, Kind, Size and Changed.

## Rationale

A folder of many textures is found faster in large pictures, a folder of many sounds in a list that shows their sizes; the pane had one size of tile and no list.

## Acceptance criteria

1. The slider sets the size of a tile's card from 48 to 160 points; it starts at 88.
2. Grid and List are two buttons of one group; the one shown is selected. Under 64 points the pane shows the list whatever is chosen, and List is shown selected; choosing Grid then sets the size to 64.
3. The list has a header with Name, Kind, Size and Changed, and one row of 24 points per folder or file, every second row striped, in the order of the grid. A row has the picture of an image, model or scene, or the icon of its kind, then the name as the tile shows it (REQ-EDITOR-131); the kind; the length of a file in units of 1000 ("880 B", "12.4 KB", "3.1 MB") or the count of items of a folder; and when it was changed, as "Just now", "5 min ago", "3 h ago", "Yesterday", "3 days ago", or else its date in UTC ("2026-11-02").
4. A narrow pane leaves out Changed, then Size, before the Name column becomes narrower than 160 points. A cell too long for its column ends in an ellipsis.
5. Rows select, open, drag and have the context menu as tiles do (REQ-EDITOR-018, REQ-EDITOR-020, REQ-EDITOR-030).

## Verification

`req_editor_132_*` in `crates/vibe-editor/tests/assets/views.rs` drive the slider and the buttons and click rows of the list; `req_editor_132_*` in `crates/vibe-editor/src/shell/assets/format.rs` check the words of sizes, counts and times. The look of the list is judged by eye with screenshots of the real editor.

## Notes

The size and the choice are kept for the run of the editor and are not saved. The columns cannot be sorted or resized yet.
