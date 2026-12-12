# Text

Text is a part of the engine ([ADR-0004](../decisions/ADR-0004-text-rendering.md)). This page describes fonts and layout, text of a game on the screen, and the debug overlay. Text in the world and interfaces inside games come later.

| Part | Crate | Knows the GPU |
|---|---|---|
| Fonts, layout, glyph pictures | `vibe-text` | No |
| Drawing on a render target | `vibe-renderer`, module `text` | Yes |
| Text of a game on the screen | `vibe-renderer`, `TextOnScreen`; `vibe-engine` draws it | Through the renderer |
| Debug overlay | `vibe-engine`, `DebugOverlay` | Through the renderer |

## Text on the screen

A game shows text by giving an entity the component `TextOnScreen` ([REQ-TEXT-005](../requirements/text/REQ-TEXT-005.md), [ADR-0019](../decisions/ADR-0019-screen-text.md)).

```rust,no_run
use vibe_engine::prelude::*;

let look = TextLook::new(32.0)
    .with_font("fonts/title.ttf")
    .with_color(Color::YELLOW)
    .with_outline(1.5, Color::BLACK);
let score = TextOnScreen::new("Score 0")
    .with_look(look)
    .at(ScreenPlace::TopRight, [-16.0, 16.0]);

let mut scene = SceneDocument::new("Level");
scene.spawn("Score").component("TextOnScreen", &score).build();
```

A system changes it as any other component. Hide it with `visible`, or remove the component.

```rust,ignore
fn show_score(score: Res<Score>, mut texts: Query<&mut TextOnScreen, With<ScoreText>>) {
    for mut text in &mut texts {
        text.text = format!("Score {}", score.0);
    }
}
```

| Field | Meaning | Default |
|---|---|---|
| `text` | The text. `\n` starts a new line | Empty |
| `look.font` | The path of a font file against the [asset root](../rendering/basics.md#where-files-are-read-from) | The built-in font |
| `look.size` | The size of the font | 20 |
| `look.color` | Linear RGBA, as the colours of materials | White |
| `look.align` | `Left`, `Center`, `Right` or `Justified`, inside the width of the text | `Left` |
| `look.width` | The width at which lines break | None: lines break only at `\n` |
| `look.outline` | A line around the glyphs: `width` and `color` | None |
| `look.shadow` | A copy of the text behind it, moved by `width` to the right and down, in `color` | None |
| `place` | A corner, the middle of an edge, or the centre of the screen. The same point of the text is put there | `TopLeft` |
| `offset` | How far the text is moved from its place, to the right and down | 0, 0 |
| `order` | Of two texts that overlap, the one with the higher order is in front | 0 |
| `visible` | Whether it is drawn | `true` |

- Lengths are in the units of the window size, as for the window itself. The scale of the display multiplies them. The engine keeps that scale in the resource `DisplayScale`; a program without a window, such as one with `HeadlessRenderer`, can insert its own.
- The text is drawn after exposure and tone mapping, at the resolution of the display, also when `RenderConfig` draws the scene smaller. So its colour on the screen is the one that was asked for.
- On the screen an outline is at most 8 pixels wide.
- A font is an asset: the text is not drawn until the font is loaded, and `WaitingForAssets` and `FailedAssets` tell about it ([Whether an asset is loaded](../rendering/basics.md#whether-an-asset-is-loaded)). A font that fails is written to the log, and the text is drawn in the built-in font.
- A text that does not change is not laid out again, and sends nothing to the GPU while the debug overlay is off.

## Fonts

`Fonts` holds the fonts that texts can use. It starts with one font, the one that comes with the engine: JetBrains Mono NL, whose characters are all equally wide. The file and its licence (SIL Open Font License 1.1) are in `crates/vibe-text/assets/fonts/`; the editor uses the same file. `vibe_text::BUILTIN_FONT_LICENSE` holds the licence text for programs that must show it.

- `Fonts::load(name, bytes)` adds a font file and returns the families in it. A `Text` refers to a font by family, weight and style.
- `FontFile` is the content of a font file that was read and checked; the engine keeps the fonts of a game as such. `Fonts::add_as(family, &file)` adds one under a family name of the caller, whatever names, weight and style the file states.
- The fonts of the operating system are used only after `Fonts::load_system_fonts()`. They differ between machines and do not exist on the web.
- When a font has no glyph for a character, the next font is tried: the family the text asks for, then the built-in font, then the other loaded fonts in the order of loading. The order is the same on every machine, so the same text has the same size everywhere.
- A font that cannot be loaded, a family that no font has, and a character that no font has are each reported once: to the log as a warning, and to `Fonts::take_reports`. A character that no font has is drawn as the empty box of the font.

## Layout

A `Text` is one or more parts, each with a `TextStyle` (family, size, line height, weight, italic, an optional colour of its own), and optionally a width at which lines break, an alignment (left, centre, right, justified) and a number of lines after which the text ends with an ellipsis.

`Fonts::layout` shapes the text with `cosmic-text`, whose types stay inside the crate, and returns a `TextLayout`. Its `size()` is the size that is drawn, without a GPU. `place(origin)` gives its glyphs at a position in whole pixels, with a `GlyphKey` for each picture, and `Fonts::rasterize` draws the picture of a glyph on the CPU.

`LayoutCache` keeps layouts between frames. A text is laid out again only when it, its style or its width changes; where it is drawn and the colour it is drawn with are not part of it. Layouts that were not asked for in a frame are dropped at `end_frame`.

```rust
use vibe_text::{Align, Fonts, LayoutCache, Text, TextStyle};

let mut fonts = Fonts::new();
let mut layouts = LayoutCache::new();
let text = Text::new("Hello, world", TextStyle::new(20.0))
    .with_width(100.0)
    .with_align(Align::Center);
let layout = layouts.get(&mut fonts, &text);
let (width, height) = layout.size();
layouts.end_frame();
```

## Drawing the glyphs

`vibe_renderer::ScreenText` draws laid out texts on a render target, without `glyphon`. Each frame, `prepare` takes the texts with their positions, colours and an optional outline, and `render` (or `draw` in a render pass of one's own) draws them.

- Glyphs are pictures of their exact size in one atlas of 1024 × 1024 pixels at one byte each: a fixed 1 MiB. A glyph that was drawn into it before is not drawn again.
- When the atlas is full, it starts again with only the glyphs of the current frame. If those do not fit either, the rest are left out and reported once; the program goes on.
- Each glyph is one quad. The outline is computed in the shader from the coverage around each pixel, so it costs no second picture.
- `ScreenText::counters()` counts GPU objects created, glyph pictures drawn, glyphs left out and restarts of the atlas. A second frame with the same texts adds nothing to the first two.

## Debug overlay

`DebugOverlay` is a resource with lines of text and a `font_size` (20 by default) in the units of the window size. The engine draws it after the frame, at the size of the display: the scale factor of the display multiplies the size, and the render scale of the picture does not change it. The text is white with a dark outline, so that it can be read over any picture.

```rust,ignore
app.insert_resource(DebugOverlay::new());
// In a system:
overlay.clear();
overlay.add_line(format!("FPS {fps:.1}"));
```

`HeadlessRenderer` draws the overlay too, if its world has one. The tests in `crates/vibe-engine/src/render/overlay/tests.rs` draw it into a texture and measure the height of its lines, its contrast over white, black and a detailed picture, and the width of lines with different digits.

## Requirements

| Requirement | What |
|---|---|
| [REQ-TEXT-001](../requirements/text/REQ-TEXT-001.md) | Text looks the same on every machine |
| [REQ-TEXT-002](../requirements/text/REQ-TEXT-002.md) | The debug overlay can be read on every display and over every picture |
| [REQ-TEXT-003](../requirements/text/REQ-TEXT-003.md) | Text is laid out correctly in all supported writing systems |
| [REQ-TEXT-004](../requirements/text/REQ-TEXT-004.md) | Text that does not change costs no layout |
| [REQ-TEXT-005](../requirements/text/REQ-TEXT-005.md) | A game can show text on the screen |
