# REQ-UI-002: A menu is laid out at its place, at the scale of the display

| Field | Value |
|---|---|
| ID | REQ-UI-002 |
| Area | UI |
| Priority | High |
| Status | Verified |
| Source | Issues #579 and #1300; [ADR-0029](../../decisions/ADR-0029-game-ui.md) and its amendment of 2026-12-26 |
| Crates | `vibe-engine` |

## Requirement

The engine SHALL lay out the items of a menu in a column on a panel that is wide enough for its texts, at a place of the screen that the menu names, with every length multiplied by the scale of the display.

## Rationale

A menu has to stay where the game put it when the window changes its size, and to be as large to the eye on a display with small pixels as on one with large pixels. Text on the screen follows the same rules (REQ-TEXT-005, criteria 2 and 3).

## Acceptance criteria

1. The items are in one column of rows, from the top, with the gap of the look between two. Every row is as wide as a button of the look, or as the widest text of the menu, of a label or of a button, whichever is more. A button is as high as the look says, and a label as high as its lines at the size of labels, 1.3 times that size for each line.
2. The panel is around the items, with the padding of the look on each side.
3. The panel is at one of the nine places of the screen (corners, middles of the edges, centre), with the same place of the panel there, moved by the offset of the menu. It stays at its place in a window of another size.
4. At a display scale of `s`, every position and length of the look is `s` times that at a scale of 1. A row that follows a text is as wide as that text at the scale, which is within a pixel of `s` times. A scale that is not a positive number is taken as 1.
5. Every edge of the panel and of the items is on a whole pixel.
6. A row is at most a share of the width of the screen, which the look gives (`widest_row`: 0.8 unless set, taken as between 0 and 1, and as 1 when it is no number). For a menu in the pixels of a fixed view ([REQ-UI-008](REQ-UI-008.md)) the screen is that view. A text that is wider is broken into lines of that width, between words, and inside a word that is itself wider. A label is as high as those lines. A button with such a text is as high as the look says or as its lines at the size of the text, whichever is more. A button of the look that is wider than the share keeps its width.
7. The texts are measured without a GPU, in the built-in font, or in the font that the menu names once that is loaded. The system that finds the cursor and the renderer lay a menu out with the same function. Both get the same layout: a game without a window has the layout of the picture, and the first frame that of every later one.
8. A world has one set of fonts, which its menus are measured with and which its renderer draws with: the built-in font and every loaded font of the game, whether a text names it or not. A character that the font of a text lacks comes from the built-in font, and then from the first font of the game that has it, in the order of the paths of the font files as the table of names holds them, then of the handles; a font without a name comes after those with one. Which font was named, loaded or drawn first does not change the order. A font that arrives changes the rows of a shown menu and its picture in the same frame.

## Verification

| Criterion | Tests |
|---|---|
| 1, 2 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_002_items_are_in_a_column_in_the_panel`. `crates/vibe-engine/src/ui/measure/tests.rs`: `req_ui_002_a_row_is_as_wide_as_the_widest_text`, against the width of the text measured apart from the menus. `crates/vibe-engine/tests/ui_menus.rs`: `req_ui_002_the_mouse_clicks_a_button_that_a_long_text_made_wider` |
| 3 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_002_the_panel_is_at_its_place`, at three places and in two sizes of the screen |
| 4 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_002_lengths_follow_the_display_scale`. `crates/vibe-engine/tests/render_features/menus.rs`: `req_ui_002_a_menu_grows_with_the_scale_of_the_display` counts the pixels of the panel in pictures at scales 1 and 2. `crates/vibe-engine/src/ui/measure/tests.rs`: `req_ui_002_rows_follow_the_text_at_the_scale_of_the_display` |
| 5 | `crates/vibe-engine/src/ui/tests.rs`: `req_ui_002_edges_are_on_whole_pixels` |
| 6 | `crates/vibe-engine/src/ui/measure/tests.rs`: `req_ui_002_a_text_wider_than_its_share_of_the_screen_is_broken_into_lines` (a message wider than the screen, and one word of 120 letters), `req_ui_002_the_look_gives_the_share_of_the_screen`, `req_ui_002_a_button_is_as_high_as_the_lines_of_its_text`, `req_ui_002_the_share_is_of_the_view_for_a_menu_in_view_pixels` |
| 7 | `crates/vibe-engine/src/ui/measure/tests.rs`: `req_ui_002_a_menu_is_measured_in_its_font_when_that_is_loaded`; every test of that file runs without a GPU. `crates/vibe-engine/tests/render_features/menus.rs`: `req_ui_002_a_long_text_is_inside_its_panel` draws a label wider than a button and one wider than the screen, and finds the panel where the layout without a GPU says, every line of the text in it and nothing outside it; `req_ui_002_a_menu_in_a_font_of_the_game_is_drawn_as_it_is_measured` draws a menu in a font of the game whose text widens its rows, and finds the panel where a world with the plugin of the menus and no renderer measures it, with the letters from edge to edge of the label. `examples/platformer/tests/play/menu_pictures.rs`: `the_message_after_the_flag_is_inside_its_panel` does the same for a text in a font of the game that is wider than a button, with the measurer of the world |
| 8 | `crates/vibe-engine/src/ui/measure/tests.rs`: `req_ui_002_a_character_of_another_font_is_measured_in_that_font` (a font that no menu names), `req_ui_002_the_font_with_the_first_path_gives_a_character` (two fonts with the character, named and loaded in both orders, and one that arrives later with its place before the other). `crates/vibe-engine/src/render/text/tests.rs`: `req_ui_002_a_font_that_arrives_changes_the_rows_and_the_picture_in_one_frame` draws a menu with such characters, puts a font into the store, and finds the letters of the next picture from edge to edge of the row that the measurer of the world gives after that picture. The order of the fonts under it: `crates/vibe-text/tests/replacements.rs` |

The scale that the engine reads from a window is not tested, as for texts.

## Notes

**As built (issues #579 and #1300).** `MenuLayout::of(menu, screen, texts)` in `crates/vibe-engine/src/ui/layout.rs` takes what measures the texts, `MenuTexts`, a resource that `UiPlugin` adds. The function that both sides use is `measured` in `crates/vibe-engine/src/ui/measure.rs`: the system that finds the cursor and the renderer both call it with the one set of fonts of the world (`crates/vibe-engine/src/game_fonts.rs`), which `MenuTexts` holds and the renderer takes from it.

- **Before issue #1300** every row was as wide as a button, whatever the texts were, so a long label ran out of its panel.
- **No space is added around a text.** A button whose text is the widest of the menu has that text from edge to edge. A look gives its buttons the width that suits their texts; the rule only keeps a text inside.
- **While the font of a menu is loading**, the renderer does not draw the menu, and the cursor is found against the layout in the built-in font, as it was found against the layout of the look before.
- **The lines of a broken text** are placed in the row as the alignment of the look says: to the left unless the look sets it, while a text of one line is centred.
- **A character that neither the font of a menu nor the built-in font has** comes from another loaded font, the same one on both sides (criterion 8, issue #1440). Before, each side had fonts of its own: the measurer those that menus name, the renderer those of the texts that it had drawn, in the order of the first drawing, so such a menu could be drawn with other rows than those that react to the mouse. The order is by the path of the font's file, and not by the time of loading, because files are read on threads and that order differs from run to run. Moving or renaming a font file can therefore change which font gives such a character. A project cannot choose the order itself.
- **A font that a game replaces in its store, or takes out of it,** is followed in the same frame ([REQ-ASSET-030](../assets/REQ-ASSET-030.md)): the set of fonts of the world is made again from the store when one of its fonts left the store or has other data there, and both sides drop what they made from the old set. The test of the font replaces it under its handle, removes it, and puts it into a new store.
- **A measurer that a program makes itself** (`MenuTexts::new()`) has the built-in font only. For the rows of a menu of the game, use the one of the world.
