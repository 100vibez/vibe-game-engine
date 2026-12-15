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

**Option 3, with a closing**, in `crates/vibe-editor/src/window/outline/`, with the work done only where the selection is:

1. *Tiles* (`tiles.wgsl`, compute). For each tile of 8 by 8 pixels: whether it has a pixel of the mask and whether all its pixels are. Then, one thread for each tile, whether the mask is within the radius r of it; the tiles near the mask and not wholly in it go into list A, with an atomic counter, and a pass of one thread writes the arguments of the indirect dispatches over it.
2. Over the tiles of list A only (`dispatch_workgroups_indirect`): along each row, the offset to the nearest pixel of the mask; along each column, the offset to the nearest pixel of the mask, which gives D and that pixel. A tile with a pixel where D > r is marked as having pixels far from the mask.
3. The tiles within r of such a tile, among those of list A, go into list B. Over them: along each row, the distance to the nearest pixel far from the mask, then along each column E, and the line's coverage: where 0 < r + 1 − E ≤ width + 1 and the pixel is not in the mask, smoothed over a pixel at its outer edge, at 35 % where the selection's depth at the nearest pixel of the mask is behind the scene's.
4. The line is drawn with an indirect draw of one square for each tile of list B, which blends the coverage over the picture in the colour of the selection.

A pass reads what it needs of a pixel outside its list from the tile's flags: far from the mask nothing is near, and wholly in the mask the distance is 0, so nothing is cleared or worked out there. Each workgroup takes one tile and keeps the strip of the rows or columns that its searches cross, the tile and r on each side, in its shared memory, so that a pixel is read from memory about 7 times and not 2r + 1 times. With nothing selected nothing is dispatched.

The width is 2 points and the radius of the closing 12 points, at the pixels to a point of the viewport. The scene's depth, which the grid already had, is now drawn when the grid is off and something is selected.

The radii are small (2 to 4 pixels of line, 12 to 24 of closing at 1 and 2 pixels to a point), where the separable passes read about as much as the jump flood and need two passes per distance instead of five or six, and they give the exact distance. The renderer's interface does not change.

### Cost

Measured on the Apple M5 at 2560 × 1440, by the clock: the passes alone, 10 at a time, the least of 40 such batches, runs of this outline and of the line before interleaved (other programs shared the GPU):

| Selection | Pixels to a point (radius) | This outline | The line of 2 pixels before |
|---|---|---|---|
| The iron gate and a lamp of the demo | 2 (24 px) | 1.5 ms | 2.2 ms |
| The iron gate and a lamp of the demo | 1 (12 px) | 1.25 ms | 2.2 ms |
| The floor and three walls, most of the picture | 2 (24 px) | 0.96 ms | 0.66 ms |
| Nothing | | nothing dispatched | nothing dispatched |

The passes over the whole picture took 11 to 17 ms before the tiles; with tiles but drawn as fragments over every pixel, 1.8 to 2.1 ms; with the lists, the compute passes and shared memory, the numbers above. What is left grows with the area that the selection and its radius cover and with the radius: the gate's bars put most of its 700 by 700 pixels within the radius of the mask, about 10,000 tiles, and each of their pixels searches up to 24 pixels along a row and a column, twice. Per pass, for the gate at 2 pixels to a point: tiles 0.2 ms, rows 0.33, columns 0.53, distances to far pixels and the line 0.3.

Working the closing out on cells of 2 by 2 pixels (one to a point) and only the line at the pixels was tried: 1.1 ms for the gate and 0.9 for the large selection, with the arcs across closed gaps in steps of 2 pixels and of another shape. It is not taken: it is not much cheaper, and it is less exact than the line above.

## Consequences

- One line around the selection, the inside and the gaps narrower than 24 points as the picture shows them; a gate seen from close enough that its gaps are wider than that has a line along each bar again.
- The line is as wide in points at any density of the screen.
- A hidden part of the selection has a fainter line.
- Three textures of the picture's size (8 and 16 bits per pixel) and a second depth texture, for the shape of the selection apart from the scene's depth.
- Wider lines or a larger closing would make the jump flood the better choice; the passes then change, and nothing else.
- The cost is in proportion to the area within the radius of the selection: a large lacy selection seen close costs most. A smaller radius of the closing costs less in proportion, and fills fewer gaps.
