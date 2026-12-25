# ADR-0037: The editor's icons are a bundled font of their own, and its type is Inter in three weights

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-25. Built with #683 |
| Date | 2026-12-14 |
| Serves | [Editor Interface Design](../editor/design.md); tracker issue #661 |

## Context

The editor has no icons. Every tool, pane, kind of entity and kind of file is a word or a coloured box (issue #661). The interface is drawn with egui (ADR-0002), which draws text from the fonts it is given and has no icon set of its own beyond a few symbols in its bundled fonts.

The editor already bundles Inter 4.1 Regular for its interface and the engine's JetBrains Mono NL for numbers and code (issue #65). Headings need a heavier weight than Regular, and egui chooses no weight by itself: a weight is a font family of its own.

Three questions follow:

1. Which icon set, under which licence?
2. How are its icons drawn in egui, without a new crate (a new crate changes `Cargo.lock`, a shared file)?
3. How are the code points of the icons kept right?

## Options for the icon set

Each was checked on 2026-12-14 against 67 meanings the editor needs (kinds of entity and of file, play controls, the tools of the viewport, visibility and lock, search, more, add, settings, the messages, the panes). "Found" counts the meanings with a fitting icon.

| Set | Licence | Version | Icons | Weights | Found |
|---|---|---|---|---|---|
| Phosphor | MIT | 2.1.2 | 1,512 per weight | thin, light, regular, bold, fill, duotone; the same code point in every weight | 67 |
| Lucide | ISC | 1.91.0 | 2,529 | one stroke | 67 |
| Tabler | MIT | 3.58.0 | 5,643 outline, 1,376 filled | three strokes and a filled subset, at other code points | 66 |
| Material Symbols | Apache 2.0 | current | 4,304 | one variable font; weight and fill are axes | 67 |
| Remix Icon | Remix Icon Licence 1.0, its own licence since 2026 | 4.9.1 | | line, fill | not counted |

- **Phosphor** is drawn on a grid of 16 at a stroke of 1/16 of the size, so at 16 points its lines fall on whole pixels at 1x and 2x. The fill weight shares every code point, so a state (on, off, playing) is a change of font, not of icon. The regular and fill fonts are 489 KB and 449 KB.
- **Lucide** has more icons but one weight. Its stroke of 2/24 is 1.33 points at 16 and blurs at 1x. A filled Play needs another set.
- **Tabler** has the most icons; its filled icons are a subset at their own code points, and its font is 2.0 MB.
- **Material Symbols** is one variable font of about 10 MB. egui draws the default instance of a variable font and cannot choose its axes, so its fill and weights are out of reach.
- **Remix Icon** left Apache 2.0 for a licence of its own; it is not considered.

## Options for drawing the icons

1. **The icon font as a fallback of the text font**, after Inter in the proportional family, so that an icon can stand in any string. This is how the crate `egui-phosphor` does it. It fails here, measured on 2026-12-14: Inter 4.1 maps 745 code points of the Private Use Area from U+E000, where the icon fonts put their icons, so many icons draw a glyph of Inter (the first prototype showed an arrow for `cube` and an "M" for `dots-three-vertical`).
2. **The icon font before the text font.** Fails too: Phosphor maps a to z for its ligatures, so text would turn into icons.
3. **A font family of its own** for the icons (`icons`, and `icons-fill` for the fill weight), with Inter after it only for glyphs the icon font does not have. An icon beside text is one `LayoutJob` of two sections, or two atoms of a button.
4. **SVG files**, rasterised at each size. Needs an SVG crate (`resvg` and its tree), which egui does not bring.

## Decision

1. **Phosphor 2.1.2, regular and fill**, bundled unmodified as `crates/vibe-editor/assets/icons/Phosphor.ttf` and `Phosphor-Fill.ttf`, with its MIT licence and a table of version and source in that folder's README, as the fonts are today.
2. **Option 3:** the icons are a font family of their own. No new crate.
3. **The code points are generated, never typed.** `scripts/editor_icons.py` reads `selection.json`, the mapping that ships with the font in the release package, and writes `crates/vibe-editor/src/shell/icons.rs`: one constant per meaning (`MESH`, `PLAY`, `VISIBLE`), the official name in its comment, and a list of all of them. A test draws every icon of that list and fails when a glyph is missing from the font. A contact sheet of the list is checked by eye against the official catalogue whenever the table changes.
4. **Type:** Inter 4.1 Regular, Medium and SemiBold (SIL OFL 1.1), each a family of its own; JetBrains Mono NL for code and the Console.

## Consequences

- About 1.8 MB more in the editor's program (icons 0.94 MB, two weights of Inter 0.84 MB). The game is not affected.
- Changing an icon is a change to one line of the script and a run of it; the meanings in code stay.
- The fonts' licences, MIT and OFL 1.1, need no change to `deny.toml`: it checks crates, not bundled files.
- Text and icons never share a family, so no text can turn into an icon and no icon into a letter of Inter.
- A later move to SVG icons (for colour icons, for instance) is a change of how `icons.rs` is drawn, not of the meanings.
