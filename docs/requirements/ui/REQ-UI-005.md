# REQ-UI-005: The renderer draws menus over the picture, and only sends what changed

| Field | Value |
|---|---|
| ID | REQ-UI-005 |
| Area | UI |
| Priority | High |
| Status | Verified |
| Source | Issue #579; [ADR-0029](../../decisions/ADR-0029-game-ui.md) |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The renderer SHALL draw each menu that is shown over the finished picture, in front of the texts on the screen, at a cost that follows what changed.

## Rationale

A menu is on the screen for many frames without a change. Rule 5 of ADR-0012 asks that the cost of a frame follows what changed, and texts on the screen already do (ADR-0019).

## Acceptance criteria

1. The panel and the buttons are drawn where the layout puts them (REQ-UI-002), in the colours of the look, after tone mapping. Outside the panel the picture does not change.
2. The text of each item is in the middle of its row.
3. The button with the focus and the button that the mouse holds down are drawn with their own looks.
4. A box has the border and the round corners of its look. A box that covers no pixel is left out.
5. A menu is in front of every text on the screen. Of two menus, the one with the higher order is in front.
6. A menu that did not change since the frame before is not laid out again and nothing of it is sent to the GPU. When the focus moves, no text is laid out and no glyph is drawn into the atlas again. When one text changes, only that text is laid out.
7. A frame without a shown menu makes no GPU object for boxes.

## Verification

| Criterion | Tests |
|---|---|
| 1, 2 | `crates/vibe-engine/tests/render_features/menus.rs`: `req_ui_005_a_menu_is_drawn_over_the_scene_where_it_is_laid_out` |
| 3 | `crates/vibe-engine/src/render/text/tests.rs`: `req_ui_005_the_focused_and_the_pressed_button_have_their_looks`. The picture test of criterion 1 draws a button with the focus |
| 4 | `crates/vibe-engine/tests/render_features/menus.rs`: `req_ui_005_a_box_has_its_border_and_its_round_corners`. `crates/vibe-renderer/src/boxes/tests.rs`: `req_ui_005_a_box_that_covers_no_pixel_is_left_out`, `req_ui_005_a_negative_border_or_corner_is_none` |
| 5 | `crates/vibe-engine/tests/render_features/menus.rs`: `req_ui_005_a_menu_is_in_front_of_texts_and_of_menus_of_a_lower_order` |
| 6 | `crates/vibe-engine/src/render/text/tests.rs`: `req_ui_005_a_menu_that_did_not_change_is_not_laid_out_or_sent_again`, with the counters of layouts, of glyphs drawn into the atlas and of uploads of boxes |
| 7 | The same file: `req_ui_005_a_frame_without_a_menu_makes_nothing_for_boxes` |

Without a GPU the tests that draw are skipped, unless `VIBE_REQUIRE_GPU` is set. No picture is stored: the tests measure the pixels.

## Notes

**As built (issue #579).** `ScreenBoxes` in `crates/vibe-renderer/src/boxes/`. The menus are drawn with the texts in `crates/vibe-engine/src/render/text/menus.rs`, in the same render pass.
