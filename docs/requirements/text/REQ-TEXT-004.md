# REQ-TEXT-004: Text that does not change costs no layout

| Field | Value |
|---|---|
| ID | REQ-TEXT-004 |
| Area | Text |
| Priority | High |
| Status | Accepted |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-text` (new), `vibe-renderer` |

## Requirement

The engine SHALL lay out a text only when the text, its style or its width changes, and SHALL keep working when many different characters are shown over time.

## Rationale

Today every line is laid out in every frame: 200 lines of about 55 characters take about 8 ms on an Apple M5, half of a frame at 60 FPS. Glyphs that were drawn once were never released, so a program that shows many different characters stopped with an error.

## Acceptance criteria

1. Drawing the same texts in a second frame lays out nothing and creates no GPU objects. The counters of REQ-RND-013 show it.
2. When one of many texts changes, only that one is laid out again.
3. Moving a text or changing its colour does not lay it out again.
4. A program that shows always new characters in changing sizes for 10,000 frames keeps running, and its memory for glyphs stays below a fixed limit.
5. When more different characters are visible at once than fit into that limit, the rest is left out and reported once. The program does not stop.
6. Texts that are not shown cost nothing.

## Verification

Tests with counters for criteria 1 to 3 and 6. Rendering tests for criteria 4 and 5.
