# ADR-0131: A menu can be laid out in the pixels of a fixed view, and is then drawn on a picture of the view's size

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-16: the pull request that added this record (#1037) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-16 |
| Serves | Issue #946, found by #928; [REQ-UI-008](../requirements/ui/REQ-UI-008.md) |
| Follows | [ADR-0029](ADR-0029-game-ui.md) (menus), [ADR-0077](ADR-0077-fixed-view.md) ("Texts on the screen and menus", which left the view open) |

## Context

ADR-0077 chose to draw texts on the screen and menus at the size of the window, also with a fixed view, and left open whether they can be placed on the view. The two 2D examples, `platformer` (a view of 480 × 270) and `sprite-game` (320 × 180), want their menus in the pixels of the view, with a font made of pixels. Each sets every length of its look to the factor of the view in a system of its own (`pixel_look::fit_to_screen`), whenever the window changes. That keeps the boxes and the size of the letters right, but not all of the menu:

- A label is 1.3 times the size of its font high (REQ-UI-002). A label of letters 3 pixels of the view large, 24 pixels of the view, is 31.2 pixels of the view high; at a factor of 4 it is 125 pixels of the window, and every button under it is one pixel of the window off the pixels of the view.
- `vibe-text` places a line and its glyphs on whole pixels of the window: the top of the letters is 0.15 times the size below the top of the line, rounded in pixels of the window, not of the view.
- The look depends on the window, so a game has to keep it up to date.

What has to be decided: where a game says that a menu is in the pixels of the view, and how such a menu is drawn so that every edge, letter and border is on whole pixels of the view.

## Options considered

### 1. Where the choice is

1. **A field of each menu**, `Menu::units`: the units of the window, as now and by default, or the pixels of the view.
2. **A setting of the fixed view**, for all menus of the game.
3. **A resource** that the game inserts.

**Recommendation: 1.** A game can show a menu of the art and a menu of the window at once, such as a debug menu over the game. A field of the component is in the scene file with the menu, as its place and its look are, and costs nothing when it has its default.

### 2. How it is drawn

1. **On a picture at the size of the view**, with the same boxes and texts of the screen, then shown over the window by the factor and at the corner of the view, with the nearest pixel (with a linear filter in a window smaller than the view, as the view). The menu is laid out in a screen of the view's size at a scale of 1.
2. **At the size of the window**, laid out in pixels of the view and every length then multiplied by the factor, with the glyphs moved so that their lines fall on pixels of the view.
3. **Inside the frame**, on the picture of the view before the pass that scales it.

**Recommendation: 1.** It puts every edge, letter, border, outline and shadow on whole pixels of the view by how it is made, at any factor and with the border around the view: the picture of the view and its menus is the same in every window, each pixel a square. Option 2 needs a rule for each thing that `vibe-text` places in pixels of the window: the baseline of each line, the height of a line, the half pixel by which a shorter line of a centred text is moved, and round corners that would stay smooth. Option 3 changes the render graph and would put the menus under the tone mapping and the post-processing that ADR-0029 keeps them out of.

Option 1 costs, with the first menu in the pixels of the view: a picture of the view's size (8 bytes a pixel, 1 MiB for 480 × 270), a second atlas of glyphs (1 MiB), the pipelines of boxes and texts for the picture's format, and one pipeline that shows it. The picture is drawn again only when a menu on it changes, and shown in each frame with one quad. A game without such a menu makes nothing of it.

The picture holds premultiplied alpha in 16-bit floats, as the boxes and the texts are drawn with premultiplied alpha. Drawn on a transparent picture and then shown over the window, a menu with parts that are not opaque looks as if it was drawn on the window, to the rounding of a 16-bit float.

## Decision

- `Menu::units`, of the type `MenuUnits`: `Window` (the default) or `ViewPixels`. Without a fixed view, `ViewPixels` is laid out as `Window`.
- `MenuArea` says where a menu is laid out and where that is in the window: the `ScreenArea` of the view (its size, a scale of 1) or of the window, the corner and the factor. The system that finds the cursor and the renderer use it, as they use the layout of REQ-UI-002, so a click lands where the button is seen. The largest width of a row of that layout (`MenuLook::widest_row`) is a share of the width of the view, not of the window.
- The menus in the pixels of the view are drawn on one picture, from the back by their order. It is shown after the texts on the screen and before the menus in the units of the window. A menu of one kind cannot be between two of the other kind; which menu takes the input does not change.
- The picture is a `PixelLayer` of `vibe-renderer`.
- The examples lay out their menus in the pixels of their views and no longer fit them to the window.

## Public names

For the maintainer to choose:

- In `vibe_engine::ui`: `MenuUnits` with `Window` and `ViewPixels`; the field `Menu::units` and `Menu::with_units`. Alternatives: `MenuUnits::View`, `Menu::in_view_pixels()`.
- In `vibe_engine::ui`: `MenuArea` with the fields `screen`, `corner` and `factor`, and `MenuArea::of`, `window`, `from_window` and `to_window`. Alternatives: `MenuSpace`, `ShownArea`.
- In `vibe-renderer`: `PixelLayer` with `FORMAT`, `new`, `size`, `resize`, `begin`, `place` and `draw`. Alternatives: `ViewLayer`, `PixelPicture`.

## Consequences

- A menu with the default units is laid out and drawn as before, also with a fixed view (REQ-RND-064, criterion 7).
- A menu in the pixels of the view is inside the view: it does not reach the border around it, also a panel that is larger than the view.
- A font that is not made of pixels looks as it does in a small picture made larger: in pixels of the view.
- Texts on the screen (`TextOnScreen`) are still drawn at the size of the window. `sprite-game` still fits its score to the window itself.

## Not decided here

- Texts on the screen in the pixels of the view.
- Menus in the units of the window placed on the view instead of the window.
