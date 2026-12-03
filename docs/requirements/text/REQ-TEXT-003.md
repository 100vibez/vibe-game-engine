# REQ-TEXT-003: Text is laid out correctly in all supported writing systems

| Field | Value |
|---|---|
| ID | REQ-TEXT-003 |
| Area | Text |
| Priority | High |
| Status | Proposed |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-text` (new) |

## Requirement

The engine SHALL arrange the characters of a text as its language and the font require, and SHALL report the size of the result without drawing it.

## Rationale

Characters cannot be placed one by one: Arabic letters join, accents move, Hebrew runs from right to left, and pairs like "AV" move closer. The widgets of `vibe-ui` guessed the width of a text from its number of bytes, which is wrong for nearly every text and twice too large for Greek.

## Acceptance criteria

1. Latin, Greek, Cyrillic, Arabic, Hebrew, Hindi, Thai, Chinese, Japanese and Korean text is arranged correctly, also when several of them are in one line.
2. A text breaks into lines at a given width, and can be aligned to the left, the centre, the right or both sides.
3. Parts of a text can have another colour, size, weight or font.
4. The size that is reported is the size that is drawn.
5. A text that does not fit can be cut off with an ellipsis.
6. The size of a text can be asked for without a GPU.

## Verification

Tests of the layout without a GPU for criteria 2 and 4 to 6. Criteria 1 and 3 by picture tests with expected pictures, checked once by looking at them.

## Notes

The fonts for the scripts of criterion 1 are part of the tests, not of the engine.
