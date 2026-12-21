# ADR-0019: Text on the screen is a component, drawn over the finished picture

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-12: the pull request that added this record (#506) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-12 |
| Serves | REQ-TEXT-005. Issue #484 |

## Context

[ADR-0004](ADR-0004-text-rendering.md) gave the engine its own fonts, layout and drawing of glyphs. Only the debug overlay uses them: one place, one size, one colour. REQ-TEXT-005 asks for text of a game, in code and in a scene file. Four things have to be chosen: what a game writes, how it names a font, where in a frame the text is drawn, and what a text costs that does not change.

## Options considered

### What a game writes

1. **One component with everything in it.** One thing to learn. Text in the world (REQ-TEXT-006) needs the same font, size, colour, alignment, width, outline and shadow, and would repeat them.
2. **Several components on one entity**: the text, its look, its place. Each can be changed alone, and REQ-TEXT-006 could use the first two. An entity with a text and no place has no meaning, and the engine has to say what it does with it.
3. **One component with the look as a struct inside.** An entity has a text or it has none, and REQ-TEXT-006 can use the struct. A scene file has one more level.

### How a game names a font

1. **By family name**, as `vibe-text` does. The program has to load the file itself first, so a scene file alone is not enough. Two files can have the same family, and a file that has only a bold weight is not found by its family alone.
2. **By the path of the file, as an asset** ([ADR-0013](ADR-0013-assets.md)). A scene file is enough, the build step of a pack finds the file, and waiting, failing and removing work as for a picture. The engine has a fourth kind of asset.

### Where it is drawn

1. **A pass of the render graph, after tone mapping.** Its time is in the report of the passes. Every scene has the pass, or the graph is made again when the first text appears. The passes and the graph know the fonts, or get laid out text.
2. **After the graph, onto the picture that it drew.** This is what the debug overlay does. Nothing changes for a frame without text. The time of the text is not in the report of the passes.
3. **Before tone mapping, in the light of the scene.** The colour on the screen then depends on exposure and tone mapping, which criterion 5 rules out.

## Decision

Option 3 for the component, option 2 for the font, option 2 for the place in the frame.

- **`TextOnScreen`** in `vibe-renderer` has `text`, `look`, `place`, `offset`, `order` and `visible`. **`TextLook`** has `font`, `size`, `color`, `align`, `width`, `outline` and `shadow`. The name `ScreenText` was taken by the type that draws glyphs.
- **The place** is one of nine: the corners, the middles of the edges and the centre (`ScreenPlace`). The same point of the box around the text is put there, so a text at the right edge grows to the left. `offset` moves it to the right and down at every place.
- **Units** are those of the window size, as for the debug overlay. The scale of the display multiplies every length. The engine writes the scale into the resource `DisplayScale`; a program without a window can write its own.
- **Colours** are linear RGBA, as the colours of materials are. On the screen the text has that colour, whatever the exposure and the tone mapping are.
- **The shadow** is a copy of the text, moved to the right and down by its width. It is not blurred.
- **The order** of two texts is a number; the higher one is in front. Texts of the same order have no stated order, but it does not change from frame to frame. The debug overlay is in front of all.
- **A font** is the path of a file against the asset root. A text whose font is loading is not drawn yet, as a model is not. A font that fails is written to the log once, and its texts are drawn in the built-in font. The text is drawn with exactly that file: the family, weight and style that the file states do not matter.
- **The same drawing for both.** The texts of the scene and the debug overlay share the fonts, the pipeline and the atlas of glyphs (`crates/vibe-engine/src/render/text.rs`).
- **A text that does not change** is not copied from the world, laid out or sent to the GPU again. When one text changes, only that one is laid out, and the quads of all are sent.

## Consequences

- A frame without a text does what it did before. A frame with texts that did not change adds one draw call and no buffer, no bind group and no upload. This holds while the debug overlay is off: both use one buffer, so with the overlay on, the texts are sent again in each frame. They are not laid out again.
- Each text is drawn up to three times: the shadow, the outline and the glyphs. An outline of one glyph never covers the glyph beside it.
- Text is drawn wherever the engine draws a scene: in a window, and in `HeadlessRenderer`.
- The time of drawing text is not in the times of the passes (REQ-RND-014).
- All texts share one atlas of 1 MiB. A game with very large letters or thousands of different characters can fill it; the glyphs that do not fit are left out and reported once.
- The widest outline that `ScreenText` draws grows from 4 to 8 pixels, so that 4 units fit on a display with a scale of 2. The debug overlay keeps its limit of 4.
- When a font is removed from its store, the engine starts again with its fonts and its atlas. That happens some seconds after the last text of that font is gone.

## Not decided here

- Text in the world (REQ-TEXT-006). It can use `TextLook` and the font assets.
- Buttons, menus, and anything that reacts to input or places several things beside each other. Decided in [ADR-0029](ADR-0029-game-ui.md).
- Several sizes or colours in one text. `vibe-text` can lay it out; the component has no form for it yet.
- A choice of weight in a font file that has several, and fonts of the operating system.
- The controls for the component in the editor.
