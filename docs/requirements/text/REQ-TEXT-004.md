# REQ-TEXT-004: Text that does not change costs no layout

| Field | Value |
|---|---|
| ID | REQ-TEXT-004 |
| Area | Text |
| Priority | High |
| Status | Implemented |
| Source | `devlog/research/text-rendering-2026-12-03.md` |
| Crates | `vibe-text`, `vibe-renderer` |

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

Tests named `req_text_004_*`: in `crates/vibe-text/tests/layout.rs` for criteria 1 to 3 and 6 on the layouts; in `crates/vibe-renderer/src/text/tests.rs` and `crates/vibe-engine/src/render/overlay/tests.rs` for criteria 1 and 2 with the counters of `ScreenText` (GPU objects made, glyphs drawn into the atlas) and of `LayoutCache`, and for criterion 3 in `req_text_004_3_a_moved_or_recoloured_text_is_drawn_without_new_work` (`crates/vibe-renderer/src/text/tests.rs`), which draws a text, moves it and makes it blue, and checks the picture and both counters; in `crates/vibe-renderer/src/text/atlas.rs` for criterion 4 (10,000 frames of always new characters in changing sizes, without a GPU) and criterion 5, which `crates/vibe-renderer/src/text/tests.rs` also checks on the GPU. The overlay is drawn after the frame that the counters of REQ-RND-013 count, so its work is not in their report yet; until it is, criterion 1 is checked with the counters of `ScreenText`.

**Not covered by a test yet (#498):** criterion 1: the counters of REQ-RND-013, which do not count the work of the overlay yet.

## Notes

**As built (issue #101).** Glyph pictures are kept in one atlas of 1024 × 1024 pixels at one byte each. When it is full, it starts again with the glyphs of the current frame; glyphs that still do not fit are left out, counted and reported once. `LayoutCache` drops the layouts that were not asked for in a frame.
