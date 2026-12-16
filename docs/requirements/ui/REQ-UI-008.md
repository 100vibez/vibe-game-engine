# REQ-UI-008: A menu can be laid out in the pixels of a fixed view and drawn on whole pixels of it

| Field | Value |
|---|---|
| ID | REQ-UI-008 |
| Area | UI |
| Priority | Medium |
| Status | Verified |
| Source | Issue #946, found by #928; [ADR-0131](../../decisions/ADR-0131-menus-in-the-pixels-of-a-fixed-view.md) |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

The engine SHALL let a menu be laid out in the pixels of the fixed view of the game, SHALL draw such a menu on whole pixels of the view at the factor and the place at which the view is shown in the window, and SHALL find the cursor over its buttons through the same factor and place.

## Rationale

A game of pixel art draws its view at a fixed size, such as 480 × 270, and shows it by a whole factor (REQ-RND-064). Its menus want the pixels of that view: letters, borders and gaps of whole pixels of the art, of the same size as those of the sprites. Before this requirement every menu was laid out in the units of the window (REQ-UI-002), and the two 2D examples set every length of their looks to the factor themselves, each time the window changed. Even so, a label of 1.3 times the size of its font was a part of a pixel of the view high, and the buttons under it were off the pixels of the view by one pixel of the window; the letters were placed in pixels of the window, not of the view.

## Acceptance criteria

1. A menu has units: those of the window, the default, or the pixels of the view. A menu in the units of the window is laid out and drawn as REQ-UI-002 and REQ-UI-005 say, also when the game has a fixed view.
2. With a fixed view of W × H pixels, a menu in the pixels of the view is laid out as in a screen of W × H at a scale of 1: its place, offset, sizes, gap and padding, the sizes of its fonts, and the widths of its borders, outlines and shadows are pixels of the view, and every edge of the panel and of the items is on a whole pixel of the view. The scale of the display does not change it.
3. Such a menu is drawn at the size of the view and shown with the view. In a window that shows the view by a whole factor N, each pixel of the menu is a square of N × N pixels of the window, from the corner of the view: inside the view, the window shows the picture of the view with its menus, each pixel made a square, at any whole factor. Nothing of the menu is drawn on the border around the view.
4. In a window that is smaller than the view, the menu is made smaller with the view, with a linear filter.
5. The cursor is found over the buttons of such a menu where they are shown: a point of the window is taken to the pixels of the view by the corner and the factor of the view. A non-modal menu takes the left button over its panel there.
6. Without a fixed view, a menu in the pixels of the view is laid out and drawn as one in the units of the window.
7. The menus in the pixels of the view are drawn in front of the texts on the screen, among themselves from the back by their order, and behind the menus in the units of the window. Which menu takes the input does not change: the one with the highest order of all.

## Verification

| Criterion | Tests |
|---|---|
| 1, 2, 6 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_008_a_menu_in_view_pixels_is_laid_out_in_the_view` (a label of 17.3 × 1.3 pixels of the view is 22 high, every edge on a pixel of the view, at a display scale of 1.5), `req_ui_008_without_a_fixed_view_view_pixels_are_window_units` |
| 1 | `crates/vibe-engine/tests/render_features/fixed_view.rs`: `req_rnd_064_texts_and_menus_are_drawn_at_the_size_of_the_window` (a menu in the units of the window, with a fixed view) |
| 2, 3, 7 | `crates/vibe-engine/tests/render_features/view_menus.rs`: `req_ui_008_a_menu_in_view_pixels_is_on_whole_pixels_of_the_view`: the picture at the size of the view, with a menu with borders, a round corner, letters with an outline and a shadow, in front of a text on the screen; in windows of 2 and 3 times the view, the second with a border around it, the picture has the same bytes as that one with each pixel made a square |
| 4 | The same file: `req_ui_008_a_smaller_window_makes_the_menu_smaller_with_the_view` |
| 5 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_008_a_point_of_the_window_is_found_in_the_view`. `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_008_the_mouse_clicks_a_button_in_view_pixels_where_it_was_drawn` |
| 7 | `crates/vibe-engine/tests/render_features/view_menus.rs`: `req_ui_008_menus_in_view_pixels_are_behind_menus_in_window_units` |

The examples `platformer` and `sprite-game` lay out their menus in the pixels of their views. Their tests in `tests/play/menu_pictures.rs` check that each pixel of the view is a square of one colour: `platformer` in windows of 1920 × 1080 and 1440 × 810, `sprite-game` in one of 1440 × 810 with a black border, which the dark layer behind the pause menu does not cover. `sprite-game` also checks that the letters of the title have four times as many pixels at 3840 × 2160 as at 1920 × 1080.

## Notes

**As built (issue #946).** `MenuUnits` and `Menu::units` in `crates/vibe-engine/src/ui/menu.rs`, `MenuArea` in `crates/vibe-engine/src/ui/layout.rs`, used by the system that finds the cursor (`ui/input.rs`) and by the renderer (`render/text/view_menus.rs`). The picture of the view is a `PixelLayer` of `vibe-renderer` (`crates/vibe-renderer/src/pixel_layer/`).

A label of two lines whose widths differ by an odd number of pixels is centred with its shorter line half a pixel off, as `vibe-text` centres lines; in the pixels of the view that half pixel is a part of a pixel of the view.
