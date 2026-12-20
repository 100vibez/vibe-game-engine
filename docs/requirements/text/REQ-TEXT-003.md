# REQ-TEXT-003: Text is laid out correctly in all supported writing systems

| Field | Value |
|---|---|
| ID | REQ-TEXT-003 |
| Area | Text |
| Priority | High |
| Status | Verified |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-text` |

## Requirement

The engine SHALL arrange the characters of a text as its language and the font require, and SHALL report the size of the result without drawing it.

## Rationale

Characters cannot be placed one by one: Arabic letters join, accents move, Hebrew runs from right to left, and pairs like "AV" move closer. The widgets of the former `vibe-ui` crate guessed the width of a text from its number of bytes, which is wrong for nearly every text and twice too large for Greek.

## Acceptance criteria

1. Latin, Greek, Cyrillic, Arabic, Hebrew, Hindi, Thai, Chinese, Japanese and Korean text is arranged correctly, also when several of them are in one line.
2. A text breaks into lines at a given width, and can be aligned to the left, the centre, the right or both sides. Without a width, the lines are aligned in the width of the longest one.
3. Parts of a text can have another colour, size, weight or font.
4. The size that is reported is the size that is drawn.
5. A text that does not fit can be cut off with an ellipsis.
6. The size of a text can be asked for without a GPU.

## Verification

Tests named `req_text_003_*`, without a GPU and without the fonts of the operating system:

- `crates/vibe-text/tests/layout.rs` for criteria 2 and 4 to 6, and for parts with their own size and colour (criterion 3).
- `crates/vibe-text/tests/scripts.rs` for each script of criterion 1 alone, and `crates/vibe-text/tests/script_lines.rs` for the scripts in one line and for parts with their own weight and their own font (criterion 3), with the fonts in `crates/vibe-text/tests/fonts`. Each script is laid out alone, and all ten in one line, once with one style and once with a part of its own font for each. The widths, numbers of glyphs and orders are those that HarfBuzz gives for the same files. The tests check that no character is missing, that Arabic letters join, that Hebrew and Arabic run from right to left also in a left-to-right line, that the Devanagari vowel sign i is drawn before its letter and that a conjunct is one glyph, that Thai marks stack, that a combining accent becomes its letter, that Chinese, Japanese and Korean stand on their squares, and that conjoining jamo become their syllable. In the pictures of the glyphs, counting only pixels with coverage, a joined Arabic word has no empty column, the Thai tone mark is above the vowel, the Hebrew dagesh is inside its letter, and the words of the line do not overlap. A bold part covers more than the same letters in regular.

## Notes

The fonts for the scripts of criterion 1 are part of the tests, not of the engine (#497).

**As built (issue #101).** `vibe_text::Text` has parts with a `TextStyle` each, a width, an `Align` and an ellipsis after a number of lines. `TextLayout::size` is the size that is drawn; the test checks that every drawn pixel is inside it.
