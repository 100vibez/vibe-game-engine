# REQ-EDITOR-217: Project Settings is a window of categories with a search

| Field | Value |
|---|---|
| ID | REQ-EDITOR-217 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; issue #855 (second review, item 7); `docs/editor/design.md`, "Design language" |
| Crates | `vibe-editor` |

## Requirement

The Project Settings window SHALL list the categories of the settings at its left under a search field, and show the settings at its right in a section per category.

## Rationale

The window of REQ-EDITOR-096 was egui's window at the top left of the editor, over the Hierarchy and the viewport's tools: one grid of thirteen rows with no grouping and no way to find a setting by name, the drop-downs of ragged widths.

## Acceptance criteria

1. The window opens in the middle of the editor, with a header (the settings icon, "Project Settings", the name of the project, a close button) and a footer that names the file the settings are written to, or why the renderer refuses them.
2. At the left: a search field, then the categories Pipeline, Shadows, Lighting and Post-processing, each with an icon. A click on a category scrolls the page to its section, and the category of the section at the top of the page is marked as selected.
3. At the right: a section per category with its title, then a row per setting: its name in a column of one width, what it does in the name's tooltip, and its control. All drop-downs have one width.
4. The search shows only the settings whose name, whose description or whose category has every word searched; the categories with none are dimmed. With none at all, the page says that nothing matches.
5. The window can be moved and resized, and does not block the editor: a change shows in the viewport behind it.
6. While the page has settings below or above what it shows, its edge on that side fades into the page over 24 points, and the page's scroll bar is shown, also while the pointer is not over it. A page that shows everything has neither.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 3 | `req_editor_217_the_window_has_categories_and_sections` in `crates/vibe-editor/tests/project_settings.rs`; the snapshot `tests/snapshots/project_settings.png` |
| 4 | `req_editor_217_the_search_shows_the_settings_that_match` in the same file |
| 5 | Inspection of screenshots of the editor with the demo project |
| 6 | `req_editor_217_a_fade_shows_where_the_page_goes_on` in `crates/vibe-editor/src/shell/theme/scroll_fade.rs`; the snapshot `tests/snapshots/project_settings.png` |
