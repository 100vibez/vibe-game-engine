# Text Rendering Assessment, 2026-12-03

What is wrong with text in the engine, and what is missing? The question came up when the numbers of the debug overlay could not be read. This page answers it from the code at `develop` `3d014ac` and from measurements. The proposal that follows from it is [ADR-0004](../../docs/decisions/ADR-0004-text-rendering.md).

## Answer

**The library that shapes the text is good. Everything that the engine built around it is missing or was made for one purpose only, the old editor.**

- Text was never a part of the engine. It is a detail of `vibe-ui`, the widget library of the editor, and the engine borrows it to draw debug lines.
- That library is about to be removed (#77). egui replaces it in the editor, but not in games. After that, the engine would have no text at all, apart from the overlay (#76).
- A game cannot show text today: no score, no subtitle, no name above a character.

## What exists

| Part | State |
|---|---|
| Shaping and layout: `cosmic-text` 0.19 | Good. Scripts, writing directions, replacement fonts, line breaks |
| Drawing: `glyphon` 0.12 | Good for flat text on the screen. A glyph has a whole-pixel position, so text cannot be turned or placed in the world |
| `TextRenderer` in `crates/vibe-ui/src/render/text.rs` | A thin layer over both, for one line with one colour |
| `DebugOverlay` in `crates/vibe-engine/src/render/` | Lines in the top left corner. The only text of the engine |

I drew Latin, Greek, Cyrillic, Arabic, Hebrew, Hindi, Thai, Chinese, Japanese and Korean text and emoji with it on macOS. All of them come out right.

## What went wrong

| Problem | Cause | State |
|---|---|---|
| Text has half its size on Retina displays | The engine never told the text renderer the scale of the display | Fixed in #96 |
| White text disappears on a bright picture | No outline, shadow or background | Fixed for the overlay in #96 |
| The program stops with `AtlasFull` after many different characters | The engine never released unused glyphs, and `prepare` panics instead of reporting an error | The cause is fixed in #96, the panic is still there |
| The program stops when the machine has no fonts | Only fonts of the operating system are used. `cosmic-text` panics without one. This is the normal case in a browser and in a small Linux container | Open |
| Every machine shows another font | Same cause. Text has another width on each system, and picture tests with text cannot work | Open |
| Every line is laid out again in every frame | Nothing is kept between frames | Open |
| Labels of the old editor are cut off or not centred | The width of a text is guessed as 0.6 × size for every **byte**, in about 20 places. A Greek letter has two bytes, so a Greek label is taken to be twice as long as it is | Goes away with `vibe-ui` |

The common reason: text was treated as "a call that draws a string" and not as something with fonts, a layout, a size and a life of its own. Nobody could ask how large a text is, so each widget guessed.

## Measurements

Apple M5, release build, a scratch program that uses `TextRenderer` without a window:

| What | Result |
|---|---|
| Creating the text renderer, which searches the system for fonts | 9 to 18 ms, in every program, also when it shows no text |
| Laying out and preparing 10 lines of about 55 characters | 0.42 ms of CPU time per frame |
| 50 lines | 1.9 to 2.0 ms |
| 200 lines | 7.8 to 8.1 ms, half of a frame at 60 FPS, for text that did not change |
| Characters that are always new, without `trim` | Stops between frame 600 and 700 |
| The same with `trim` | No problem in 4,000 frames |
| No font on the machine | Stops at the first text |

## What is missing

**For the engine itself**

- Fonts that come with the engine, so that the overlay looks the same everywhere and always works.
- Text with equally wide digits, so that numbers do not jump while they change.
- Text in pictures that are drawn without a window, so that tests can check it.

**For games**

- Fonts as assets of the game, with families, weights and an order of replacement fonts.
- Text on the screen: several lines, alignment, colours and styles inside a text, outline and shadow, a position relative to the edges of the screen.
- Text in the world: signs, names above characters, damage numbers. Hidden by objects or not, sharp from near and from far.
- The size of a text before it is drawn. Every interface needs it.
- Text that costs nothing while it stays the same.

**Later, with interfaces inside games**

- Text input with a cursor, selection, clipboard and input methods.
- Translations, with texts chosen by language.
- Access for screen readers.

## Recommendation

1. Make text a part of the engine with its own crate for fonts and layout. Draw it in the renderer.
2. Keep `cosmic-text`. Replace `glyphon` with drawing of our own, because text in the world, effects and the frame graph need control over it.
3. Ship fonts. System fonts are only an addition.
4. Start with what the overlay needs. It is small, it unblocks the removal of `vibe-ui`, and step 1 of the renderer design needs a readable overlay for its times per pass.
