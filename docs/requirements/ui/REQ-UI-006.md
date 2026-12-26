# REQ-UI-006: A game sets the look of a menu: font, colours and sizes

| Field | Value |
|---|---|
| ID | REQ-UI-006 |
| Area | UI |
| Priority | Medium |
| Status | Verified |
| Source | Issue #579; [ADR-0029](../../decisions/ADR-0029-game-ui.md) |
| Crates | `vibe-engine` |

## Requirement

A menu SHALL be drawn in the font, colours and sizes that the game sets in its look.

## Rationale

A game that looks like the engine's default is not a game. Shipped engines have themes or styles for this (ADR-0029).

## Acceptance criteria

1. The look has the font, size, colour, outline and shadow of the text, the size of labels, the size of a button, the widest row as a share of the screen (REQ-UI-002, criterion 6), the gap, the padding, and a look for the panel and for a button that is normal, has the focus, or is held down. Each of these four has a colour, a border with a width and a colour, a radius of the corners, and an optional colour of the text on it.
2. The text of a button is drawn in the colour of the text of its box when that has one, and in that of the menu when not. A label is drawn at the size of labels.
3. Widths of borders and radii of corners are multiplied by the scale of the display.
4. The font is the path of a file, loaded as an asset: a scene lists it with its assets, the entity waits for it, a menu whose font is loading is not drawn, and a font that is missing marks the entity as failed.

## Verification

| Criterion | Tests |
|---|---|
| 1 | `crates/vibe-engine/tests/ui_scene.rs`: `req_ui_001_a_scene_file_gives_the_menu_back` sets every field. The picture tests of REQ-UI-002 and REQ-UI-005 draw sizes and colours of the look |
| 2 | `crates/vibe-engine/src/render/text/menus.rs`: `req_ui_006_the_text_of_an_item_has_the_look_of_the_menu_and_of_its_box` |
| 3 | The same file: `req_ui_006_a_box_has_the_look_at_the_scale_of_the_display` |
| 4 | `crates/vibe-engine/tests/ui_scene.rs`: `req_ui_006_the_font_of_a_menu_is_an_asset_of_its_scene`, `req_ui_006_a_game_loads_the_font_of_a_menu`. `crates/vibe-engine/src/render/text/tests.rs`: `req_ui_006_a_menu_waits_for_its_font` |

## Notes

**As built (issue #579).** `MenuLook` and `BoxLook` in `crates/vibe-engine/src/ui/look.rs`; the handle of the font is `MenuAssets`.

Not covered: a change of the look over time, such as a colour that fades when the focus moves.
