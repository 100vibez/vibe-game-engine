# ADR-0004: Text is a part of the engine, with its own fonts and drawing

| Field | Value |
|---|---|
| Status | Accepted by the maintainer (#98; recorded on 2026-12-09, #334) |
| Date | 2026-12-03 |
| Serves | REQ-TEXT-001 to REQ-TEXT-006 |

## Context

The engine draws text through `vibe-ui`, which ADR-0002 removes. egui takes its place in the editor only. Without a decision, the engine has no text for games.

The [assessment of 2026-12-03](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/text-rendering-2026-12-03.md) found that shaping is good (`cosmic-text`), and that everything around it is missing: fonts that come with the engine, text that is kept between frames, text in the world, and a way to ask how large a text is.

Three questions belong together: where text lives, who lays it out, and who draws it.

## Options considered

### Who lays it out

| Option | For | Against |
|---|---|---|
| **`cosmic-text`** | In use and tested here with ten scripts. Writing directions, replacement fonts, line breaks, alignment, cursor and selection. Does not depend on `wgpu` | Panics when it has no font at all |
| `parley` | Same scope, from a project that also works on drawing | Nothing here uses it. No known gain over what we have |
| Own code | Full control | Shaping is years of work. Not an option |

### Who draws it

| Option | For | Against |
|---|---|---|
| `glyphon` | Works today | Flat text with whole-pixel positions only: no turning, no text in the world, no outline. Each `wgpu` upgrade waits for it |
| egui | Comes with the editor | Made for tools. Its look and its way of working do not fit games, and the engine would depend on it |
| **Own drawing in `vibe-renderer`** | The same glyphs on the screen and in the world. Outline, shadow and glow in the shader. A feature of the frame graph like every other one. Works at the base level, and so on the web | Our code to write and keep. `glyphon` as a whole has about 1,600 lines, which shows the size |

### How a glyph is stored

| Option | For | Against |
|---|---|---|
| Picture in its exact size | The sharpest result for small text | A new picture for every size. Blurred when it is scaled |
| Distance field | One picture for all sizes. Outline and glow are nearly free | Small text is softer, and very thin strokes can break |

Games need both: small text on the screen, and text that is scaled, turned or far away.

## Decision

1. **A new crate, `vibe-text`,** holds fonts and layout. It does not know the GPU. It can be asked for the size of a text, and it keeps a layout until the text changes.
2. **Layout uses `cosmic-text`.** Its types stay inside the crate, so that it can be replaced.
3. **Drawing is our own, in `vibe-renderer`.** `glyphon` is removed together with `vibe-ui`.
4. **Glyphs are stored as pictures for text on the screen, and as distance fields for text in the world** and for text that is scaled. The first version has only pictures.
5. **The engine ships one font,** JetBrains Mono NL, for its overlay and as the last replacement. Its digits are equally wide. The maintainer has already chosen it for the editor (#65).
6. **Games bring their fonts as assets.** System fonts are off unless a game asks for them, because they differ between machines and do not exist on the web.

## Order

| Stage | Result | When |
|---|---|---|
| 1. Foundation | `vibe-text`, the built-in font, drawing on the screen, and the debug overlay on top. Replaces the work of #76 | Now. The times per pass of step 1 of the renderer design are shown there |
| 2. Text on the screen for games | A component with font, size, colours, alignment, outline, position | After stage 1 |
| 3. Text in the world | Distance fields, hidden by objects or not | With the frame graph, step 5 of the renderer design |
| 4. Interfaces inside games | Built on `vibe-text`. Text input, translations, screen readers | Needs its own decision |

## Consequences

- The workspace gets a new crate and the root `Cargo.toml` changes. `cosmic-text` becomes a direct dependency, and it is already in `Cargo.lock`.
- The font adds about 200 KB to every program, and its license text (OFL-1.1) comes with it. The editor and the engine should use the same file.
- #76 is replaced by stage 1. #77 can remove `vibe-ui` and `glyphon` afterwards, as planned.
- The editor keeps egui and its text. Text of a game that is shown in an editor viewport is drawn by the engine.
- Picture tests can contain text, because the font is the same everywhere.
- A text with characters that no font has shows an empty box and is reported once. To support Chinese, for example, a game ships a font for it.
