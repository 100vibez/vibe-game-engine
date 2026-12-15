# REQ-TEXT-003: Text is laid out correctly in all supported writing systems

| Field | Value |
|---|---|
| ID | REQ-TEXT-003 |
| Area | Text |
| Priority | High |
| Status | Implemented |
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

Tests named `req_text_003_*` in `crates/vibe-text/tests/layout.rs`, without a GPU, for criteria 2 and 4 to 6, and a test of parts with their own size and colour for criterion 3. Criterion 1, and the weight and font of criterion 3, need picture tests with fonts for the scripts, which are still to be written.

**Not covered by a test yet (#497):** criterion 1: the whole criterion; the engine has one font, JetBrains Mono, and no font for the scripts is in the tests. Criterion 3: parts with their own weight and their own font.

## Notes

The fonts for the scripts of criterion 1 are part of the tests, not of the engine.

**As built (issue #101).** `vibe_text::Text` has parts with a `TextStyle` each, a width, an `Align` and an ellipsis after a number of lines. `TextLayout::size` is the size that is drawn; the test checks that every drawn pixel is inside it.
