# REQ-TEXT-001: Text looks the same on every machine

| Field | Value |
|---|---|
| ID | REQ-TEXT-001 |
| Area | Text |
| Priority | High |
| Status | Implemented |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-text`, `vibe-engine` |

## Requirement

The engine SHALL draw text with fonts that come with the engine or the game, so that the same text has the same shape and size on every machine.

## Rationale

Text used the fonts of the operating system (`TextRenderer` of the former `vibe-ui` crate, removed in #77): another one on macOS, Windows and Linux. Where there was none, as in a browser or a small container, the program stopped.

## Acceptance criteria

1. On a machine without any fonts, the engine draws text with its built-in font.
2. The same text, font and size give the same width and the same line breaks on macOS, Windows and Linux.
3. A game can load fonts from its assets and refer to them by family, weight and style.
4. A font that cannot be loaded is reported once, and its text is drawn with the next font in the order of replacements.
5. A character that no font contains is drawn as an empty box and reported once. The other characters are not affected.
6. Fonts of the operating system are used only when the game asks for it.

## Verification

Tests named `req_text_001_*` in `crates/vibe-text/tests/fonts.rs`, without a GPU and with only the built-in font, for criteria 1 and 3 to 6. For criterion 3, `req_text_001_3_a_weight_and_a_style_choose_their_face` loads the regular, bold and italic faces of Inter, from `crates/vibe-text/tests/fonts/`, and checks that weight 700 and the italic style choose their face. Criterion 2 by `req_text_001_2_widths_and_line_breaks_are_fixed_numbers`, which has fixed expected widths and line breaks. The workflow `.github/workflows/text-platforms.yml` runs this one test on Linux, macOS and Windows for each pull request and each push to `develop` that changes `vibe-text`, the fonts its tests include or the build settings. A run fails if the test did not run (#496).

A weight that the family does not have takes the nearest face, as CSS chooses it: `req_text_001_3_a_weight_or_a_style_the_family_lacks_uses_the_nearest_face` loads one face at a time and then the regular and bold faces together. `req_text_001_3_a_variable_font_draws_the_weight_asked_for` checks that a variable font draws each weight of its range as asked (#492).

## Notes

The choice of the built-in font is in `docs/decisions/ADR-0004-text-rendering.md`.

**As built (issue #101).** `vibe_text::Fonts` starts with the built-in font only, `crates/vibe-text/assets/fonts/JetBrainsMonoNL-Regular.ttf`, which the editor uses too. The order of replacements is fixed in the crate and does not come from the operating system: the family a text asks for, the built-in font, then the other fonts in the order in which they were added (since issue #1440 the crate tells the shaping library that order by name; before, a font with "Emoji" in its name came first, and a font added after a file with several faces came before it). The locale is fixed to `en-US`. Reports go to the log once and to `Fonts::take_reports`.
