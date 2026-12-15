# ADR-0096: The outline of the selection is drawn from the distance to its mask, closed

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-EDITOR-240, REQ-EDITOR-071 (criterion 3). Issue #824 |

## Context

The viewport marks the selection with a line in the colour of the selection, drawn by the editor over the engine's finished picture. The editor draws the depth of the selected meshes alone into a texture of its own (`SceneRenderer::draw_depth_of`, ADR-0020): the pixels with a depth are the mask of the selection. The line was every pixel outside the mask within 2 pixels of it, found by reading the whole disc of 2 pixels around each pixel (25 reads).

Since a selected entity is outlined with the meshes under it (REQ-EDITOR-221), the demo's iron gate is outlined as a whole, and the line ran around every bar and along both sides of every gap between bars: most of the gate turned orange. The line was 2 pixels wide at any density of the screen, so half as wide in points at 2 pixels to a point, and a part of the selection hidden behind something else had the same line as one in view.

The bar is the editors of shipped engines: one line of constant width in points around the silhouette of the whole selection, the inside left as it is, and a fainter line where the selection is hidden.

## Options considered

Each way starts from the same mask and has to give, for each pixel outside it, its distance to the mask (for a line of constant width, smoothed at its outer edge), and which pixel of the mask is nearest (to tell whether that part is hidden).

1. **The edge of a stencil.** The selected meshes are drawn into the stencil, then drawn again made larger, where the stencil is clear: as silhouette edges are drawn by enlarged back faces (Raskar and Cohen, "Image precision silhouette edges", I3D 1999), with the meshes pushed out along their normals by a width in pixels. It costs a second drawing of the selected meshes and no pass over the picture. But a mesh with hard edges (a box, the bars of the gate) has split normals and its pushed-out faces leave gaps at the corners; the width follows the mesh, not the picture, so it is not constant; the gaps between bars still get two lines; and it needs a pipeline of the renderer for the editor, which changes the renderer's interface.
2. **The jump flood algorithm** (Rong and Tan, "Jump flooding in GPU with applications to Voronoi diagram and distance transform", I3D 2006). Every pixel keeps the nearest pixel of the mask that it has heard of, and in each pass asks its 8 neighbours at a step that halves from pass to pass. For a radius R it takes 1 + log2 R passes of 9 reads; it is not exact (a few pixels per picture get a slightly further pixel), which an extra pass of step 1 mostly mends (Rong and Tan, "Variants of jump flooding algorithm for computing discrete Voronoi diagrams", ISVD 2007). Its cost grows with the logarithm of the radius, so it suits wide lines and large closings.
3. **Separable distance in two passes** (Rosenfeld and Pfaltz, "Sequential operations in digital picture processing", JACM 1966; Meijster, Roerdink and Hesselink, "A general algorithm for computing distance transforms in linear time", 2000). A pass along the rows finds, for each pixel, the nearest pixel of the mask in its row; a pass along the columns takes the nearest of those, weighting each row by its distance. The result is the exact Euclidean distance and the nearest pixel, up to the radius R that the passes search: 2 passes of up to 2R + 1 reads, each stopping at the first hit along a row. Its cost grows with the radius, so it suits small radii.

The line around the gate's gaps is the mask's own edge, whichever way the distance is found. To draw one line around the silhouette, the mask is first **closed** with a disc of radius r (Serra, *Image Analysis and Mathematical Morphology*, 1982): widened by r and narrowed by r again, so that gaps narrower than 2r count as inside. With distances that is two transforms: the distance D to the mask, then the distance E to the pixels with D > r; the closed shape is E > r, and r + 1 − E is the distance outside it. Filling every hole whatever its size would need the connected parts of the picture, which takes many passes on a GPU and is left out.

## Decision

**Option 3, with a closing**, in `crates/vibe-editor/src/window/outline.rs` and `outline.wgsl`:

1. along each row, the offset to the nearest pixel of the mask (up to r);
2. along each column, the offset to the nearest pixel of the mask: D and that pixel;
3. along each row, the distance to the nearest pixel with D > r;
4. the line: along the column, E; drawn where 0 < r + 1 − E ≤ width + 1 and the pixel is not in the mask, smoothed over a pixel at its outer edge, at 35 % of its opacity where the depth of the selection at the nearest pixel of the mask is behind the depth of the scene.

Most of the picture is far from the selection, and there passes 1 and 2 search the whole radius and find nothing; inside a large selection, passes 3 and 4 do the same. Before passes 1 and 3, two passes over tiles of 8 by 8 pixels mark the tiles within the radius of the mask, and of the pixels far from it; the passes over pixels read one flag and stop in the other tiles. That took the cost at 2560 × 1440 from 11 to 17 ms to under 2 ms.

The width is 2 points and the radius of the closing 12 points, at the pixels to a point of the viewport. The scene's depth, which the grid already had, is now drawn when the grid is off and something is selected.

The radii are small (2 to 4 pixels of line, 12 to 24 of closing at 1 and 2 pixels to a point), where the separable passes read about as much as the jump flood and need two passes per distance instead of five or six, and they give the exact distance. The renderer's interface does not change.

Measured on the Apple M5 at 2560 × 1440 (2 pixels to a point, radius 24), by the clock over 300 runs of the passes alone with nothing else of the editor queued, the least of four runs interleaved with the line before (other work shared the GPU):

| Selection | This outline | The line of 2 pixels before |
|---|---|---|
| The iron gate and a lamp of the demo | 2.0 ms | 2.3 ms |
| The floor and three walls, most of the picture | 2.1 ms | 0.7 ms |

With an earlier closing of 10 points, the gate and the lamp took 1.6 ms at 1 pixel to a point, and 1.4 ms at 2 with a closing of only 2 points: most of the cost is the passes over every pixel, which stop at once in most of them; the work near the selection's edge is the rest. The line before read 25 pixels around every pixel outside the selection, so a selection that covered the picture was cheap for it. These times leave out the two depth pictures, of the scene and of the selection, which the outline needs as before.

## Consequences

- One line around the selection, the inside and the gaps narrower than 24 points as the picture shows them; a gate seen from close enough that its gaps are wider than that has a line along each bar again.
- The line is as wide in points at any density of the screen.
- A hidden part of the selection has a fainter line.
- Three textures of the picture's size (8 and 16 bits per pixel) and a second depth texture, for the shape of the selection apart from the scene's depth.
- Wider lines or a larger closing would make the jump flood the better choice; the passes then change, and nothing else.
- The fixed part of the cost, the passes over every pixel, can go by drawing only the tiles near the selection, from a list that a pass of the tiles writes and an indirect draw reads. It is left for when the outline's cost matters.
