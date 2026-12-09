# The font of the engine

| File | Font | Version | Source | Licence |
|---|---|---|---|---|
| `JetBrainsMonoNL-Regular.ttf` | JetBrains Mono NL (no ligatures), Regular | 2.304 | <https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304> (`fonts/ttf`) | SIL Open Font License 1.1, `JetBrainsMono-OFL.txt` |

The file is unmodified. It is the built-in font of the engine (`docs/decisions/ADR-0004-text-rendering.md`)
and the editor's font for the console, numbers and code (issue #65). Both use this one file.

A program that contains the font must also carry its licence text, `JetBrainsMono-OFL.txt`.
`vibe_text::BUILTIN_FONT_LICENSE` holds it for that purpose.
