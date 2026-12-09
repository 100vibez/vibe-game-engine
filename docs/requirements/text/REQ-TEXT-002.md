# REQ-TEXT-002: The debug overlay can be read on every display and over every picture

| Field | Value |
|---|---|
| ID | REQ-TEXT-002 |
| Area | Text |
| Priority | High |
| Status | Verified |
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

Tests named `req_text_002_*` in `crates/vibe-engine/src/render/overlay/tests.rs`. They draw the overlay into a texture without a window (criterion 5) and measure: the distance between two lines at scale 1 and 2 (criterion 1) and at another size (criterion 4); that every pixel of text stays white and has a black outline pixel within 3 pixels over white, over black and over a picture in which every pixel has another colour (criterion 2); the right edge of lines with different digits (criterion 3); and the distance between lines after a frame of the renderer at a render scale of 0.5 (criterion 6). The renderer's own test `req_text_002_2_an_outline_makes_text_stand_out_from_white_and_black` is in `crates/vibe-renderer/src/text/tests.rs`.

## Notes

Replaces the goal of issue #76, which only asks for the same information without `vibe-ui`.

**As built (issue #101).** `DebugOverlay` has a `font_size` (20 by default) in the units of the window size; the scale factor of the display multiplies it. The text is white with a black outline 1.5 units wide, drawn by `vibe_renderer::ScreenText` over the finished frame at the size of the display.
