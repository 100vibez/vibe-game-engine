# REQ-EDITOR-240: The selection is outlined by one line of constant width around its silhouette

| Field | Value |
|---|---|
| ID | REQ-EDITOR-240 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #824; REQ-EDITOR-071, criterion 3; `docs/decisions/ADR-0096-the-outline-from-a-distance-to-the-selection.md` |
| Crates | `vibe-editor` |

## Requirement

The viewport SHALL mark the selection with one line of constant width in points around the silhouette of all that is selected, outside it, SHALL leave the pixels of the selection and the gaps narrower than a set width between its parts as the picture without a selection shows them, and SHALL draw the line fainter where the selected surface next to it is hidden behind something else.

## Rationale

The outline was drawn around every pixel of the selected meshes' shape, 2 pixels wide at any density of the screen. Since #794 a selected entity is outlined with the meshes under it (REQ-EDITOR-221), and on the demo's iron gate the line went around every bar and through every gap between bars: most of the gate turned orange and the model could no longer be seen. On a screen of 2 pixels to a point the line was half as wide as on one of 1, and a hidden part of the selection had the same line as a seen one.

Editors of shipped engines draw one line of constant width around the silhouette of the whole selection, keep the inside as it is, and draw a fainter line where the selection is hidden. The ways to draw such a line from a mask of the selection are compared in ADR-0096.

## Acceptance criteria

1. The line is 2 points wide outside the selection's edge: 2 pixels at 1 pixel to a point and 4 at 2, within half a pixel, measured across a straight edge along the pixels, and within a third of a pixel across an edge at 20 degrees, from what it covers of each pixel.
2. The pixels of the selection are those of the picture without a selection, also those of a bar 2 pixels wide: a thin part is not filled in.
3. A gap between two selected parts narrower than 24 points (twice the radius of the closing, 12 points) has no line in it; a gap wider than that has a line along each side.
4. Where the selected surface nearest to a pixel of the line is hidden behind another mesh, the line there is drawn at 35 % of its opacity; where it is seen, at full opacity.
5. The line has the editor's colour of the selection, and its outer edge is smoothed over a pixel.
6. While the camera, the scene, the size of the viewport and the selection stay as they are, the line is drawn again without being worked out, and the same picture results; a change of any of them, such as a selected entity moved, moves the line with it.

## Verification

GPU tests with no window in `crates/vibe-editor/tests/viewport_renderer/outline.rs`, named `req_editor_240_*`.

| Criterion | Test |
|---|---|
| 1 | `req_editor_240_the_line_is_two_points_wide` and `req_editor_240_the_line_is_two_points_wide_on_a_slanted_edge`, at 1 and 2 pixels to a point |
| 2 | `req_editor_240_a_thin_bar_is_not_filled` |
| 3 | `req_editor_240_a_narrow_gap_has_no_line` |
| 4 | `req_editor_240_a_hidden_part_has_a_fainter_line`, and `req_editor_071_the_selection_has_an_outline` |
| 5 | `req_editor_071_the_selection_has_an_outline` |
| 6 | `req_editor_240_a_still_view_keeps_the_line_and_a_move_redraws_it` |

Inspection: screenshots of the demo's Courtyard with the iron gate and a lamp selected, before and after.

## Notes

The closing fills gaps up to a width on the screen, not in the scene: a gate seen from close enough that the gaps between its bars are wider than 24 points has a line along each bar again, thin against the bars.

REQ-EDITOR-280 draws the collider wire as an editor overlay after the selection pass. Criterion 2 measures the selection outline itself.
