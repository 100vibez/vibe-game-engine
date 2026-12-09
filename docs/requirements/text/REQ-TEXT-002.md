# REQ-TEXT-002: The debug overlay can be read on every display and over every picture

| Field | Value |
|---|---|
| ID | REQ-TEXT-002 |
| Area | Text |
| Priority | High |
| Status | Accepted |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

The text of the debug overlay SHALL have the same apparent size on displays of any pixel density, and SHALL stand out from any picture behind it.

## Rationale

The overlay was drawn in physical pixels and in plain white. On a Retina display it had half its size, and over a bright scene it could not be seen. Pull request #96 repairs both with the old text renderer, and only by looking at a window can it be checked.

## Acceptance criteria

1. At a display scale of 2, a line is twice as many pixels high as at a scale of 1.
2. The text stays readable over white, over black and over a detailed picture.
3. Digits are equally wide, so that a number that changes does not move the text after it.
4. The size can be changed by the program.
5. The overlay can be drawn without a window, so that tests can check it.
6. The overlay is never scaled with the render scale of the picture.

## Verification

Rendering feature tests for criteria 1 to 3, 5 and 6: they measure the height of a line, the contrast between text and background, and the width of lines with different digits. Criterion 4 by one of these tests.

## Notes

Replaces the goal of issue #76, which only asks for the same information without `vibe-ui`.
