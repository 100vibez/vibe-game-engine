# REQ-UI-002: A menu is laid out at its place, at the scale of the display

| Field | Value |
|---|---|
| ID | REQ-UI-002 |
| Area | UI |
| Priority | High |
| Status | Verified |
| Source | Issue #579; [ADR-0029](../../decisions/ADR-0029-game-ui.md) |
| Crates | `vibe-engine` |

## Requirement

The engine SHALL lay out the items of a menu in a column on a panel, at a place of the screen that the menu names, with every length multiplied by the scale of the display.

## Rationale

A menu has to stay where the game put it when the window changes its size, and to be as large to the eye on a display with small pixels as on one with large pixels. Text on the screen follows the same rules (REQ-TEXT-005, criteria 2 and 3).

## Acceptance criteria

1. The items are in one column, from the top, with the gap of the look between two. Each is as wide as a button of the look. A button is as high as the look says, and a label as high as its lines at the size of labels, 1.3 times that size for each line.
2. The panel is around the items, with the padding of the look on each side.
3. The panel is at one of the nine places of the screen (corners, middles of the edges, centre), with the same place of the panel there, moved by the offset of the menu. It stays at its place in a window of another size.
4. At a display scale of `s`, every position and length is `s` times that at a scale of 1. A scale that is not a positive number is taken as 1.
5. Every edge of the panel and of the items is on a whole pixel.

## Verification

| Criterion | Tests |
|---|---|
| 1, 2 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_002_items_are_in_a_column_in_the_panel` |
| 3 | The same file: `req_ui_002_the_panel_is_at_its_place`, at three places and in two sizes of the screen |
| 4 | The same file: `req_ui_002_lengths_follow_the_display_scale`. `crates/vibe-engine/tests/render_features/menus.rs`: `req_ui_002_a_menu_grows_with_the_scale_of_the_display` counts the pixels of the panel in pictures at scales 1 and 2 |
| 5 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_002_edges_are_on_whole_pixels` |

The scale that the engine reads from a window is not tested, as for texts.

## Notes

**As built (issue #579).** `MenuLayout::of` in `crates/vibe-engine/src/ui/layout.rs`. The renderer and the system that finds the cursor use the same function.
