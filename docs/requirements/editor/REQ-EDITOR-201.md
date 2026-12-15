# REQ-EDITOR-201: The recent projects are rows that the keyboard chooses and opens

| Field | Value |
|---|---|
| ID | REQ-EDITOR-201 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #792; `docs/editor/design.md`, "Project browser" |
| Crates | `vibe-editor` |

## Requirement

The project browser SHALL list each recent project as a row with a picture, its name, its folder and when it was last opened, SHALL keep one of them selected, and SHALL let the keyboard choose, open and find a project.

## Rationale

The browser listed each project as a plain button over a line of body text with its whole path; nothing was selected when it opened, so Open was disabled and Enter did nothing, and a long path ran out of the dialog.

## Acceptance criteria

1. Each row shows, from the left: a picture of 36 points (the first letters of the first two words of the name on a colour of a kind: the one its name chooses, or else the next that no project above it in the list has, so that up to seven projects never share a colour), the name in Inter Medium and under it the folder in Small text, and at the right when the project was last opened ("2 hours ago").
2. A folder too long for its row is cut in its middle with an ellipsis, keeping more of its end, so that the drive and the project's folder both show; the whole folder is the tooltip of the row's folder.
3. When the browser opens, the first project is selected. A click selects a row; a double click, Enter or Open opens the selected project.
4. Up and Down move the selection, Home and End go to the first and the last row, and the list scrolls to keep the selected row in view. These keys, and Enter, also work while the user types in the search.
5. The search field ("Search projects") filters the rows by name and folder, ignoring case; Ctrl+F (Cmd+F on macOS) puts the focus in it. When the selected project is filtered out, the first one shown is selected; when none matches, the page says `No project matches "<search>"`.
6. The selected row has the fill `selection` and a bar of `accent` at its left; the row under the pointer `bg.hover`; every second row the stripe `bg.stripe`.
7. Open is the primary button, in `accent.fill`; it is disabled, with a tooltip that says why, while no project or a missing one (REQ-EDITOR-202) is selected. The footer says what the keys do.
8. With no recent project, the page shows an icon in a circle, "No recent projects", "Create a project, or open one from its folder." and the buttons Open Other... and New Project..., the second primary.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/project_browser.rs` and `crates/vibe-editor/tests/dialogs.rs`, named `req_editor_201_*`, and the unit tests `req_editor_201_a_long_path_is_cut_in_its_middle_to_fit` and `req_editor_201_the_pictures_of_a_list_have_colours_of_their_own` in `crates/vibe-editor/src/shell/dialogs/browser/fit.rs`. Criteria 1, 6 and 8 by the snapshots `project_browser_*` and the screenshots of the pull request.

## Notes

A project has no picture of its own yet; a later step may keep a picture of the viewport in the project's `.vibe/Saved` folder and show it here.
