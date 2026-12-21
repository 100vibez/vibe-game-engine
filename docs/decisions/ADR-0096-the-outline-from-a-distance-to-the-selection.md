# ADR-0096: The outline of the selection is drawn from the distance to its mask, closed

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#831) was merged, which this record named as the maintainer's acceptance |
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

**Option 3, with a closing**, in `crates/vibe-editor/src/window/outline/`, worked out on cells of a point, only where the selection is, and only when something changed:

1. *Cells.* The closing is worked out on cells of `factor` by `factor` pixels, the pixels to a point rounded (1 at 1x, 2 at 2x); a cell is in the mask when one of its pixels is. The radius is 12 cells.
2. *Tiles* (`tiles.wgsl`, compute). For each tile of 8 by 8 cells: whether it has a cell of the mask, and whether all its cells are (the cell mask is kept for the next passes). Then, one thread for each tile, whether the mask is within the radius; the tiles near the mask and not wholly in it go into list A, with an atomic counter, and a pass of one thread writes the arguments of the indirect dispatches.
3. Over the tiles of list A only (`dispatch_workgroups_indirect`): along each row the offset to the nearest cell of the mask, then along each column, which gives D and that cell. A tile with a cell where D > r is marked as having cells far from the mask; the tiles within r of such a tile go into list B. Over them: along each row the distance to the nearest far cell, then along each column E, the distance of each cell to the far cells, kept as a texture of the cells.
4. *Pixels* (`pixels.wgsl`), over the pixels of the tiles of list B. E is read between the centres of the four nearest cells, as a distance field keeps the edges of text smooth at any size (Green, "Improved alpha-tested magnification for vector textures and special effects", SIGGRAPH 2007), and tells whether the pixel is in the closed shape; a pixel in it, or further out than the line reaches, is done. Near the mask the distance is the exact one to the mask's own pixels, looked for within the line's width in a block of the mask in shared memory, less as much as the closing brings the shape's edge nearer, which is the difference of two distances read the same way between the cells: to the cells of the mask and to the cells far from it. Where the closing changes nothing the two are the same, and the line's inner and outer edges are those of the pixels. Only across a closed gap, further from the mask than the line reaches, is the line drawn from the cells' distance alone. At 1x the cells are the pixels, and the distance is the smaller of the exact distance to the mask and r + 1 − E. The line covers a pixel from 0 to the width out, smoothed over a pixel at its outer edge, at 35 % where the selection's depth at the nearest pixel of the mask is behind the scene's.
5. The line is drawn with an indirect draw of one square for each tile of list B, which blends the coverage over the picture in the colour of the selection.
6. *Nothing changed.* When the renderer's camera, scene, size and configuration are as they were for the last picture (`SceneRenderer::pictures_since_change` is more than 1, a method added for this) and the outlined entities, the pixels to a point and the counts of what the picture draws (which change when a model has loaded) are those of the last outline, only step 5 runs, and the depth of the scene is not drawn for the outline. With nothing selected nothing runs. Whether the renderer has settled is not enough: without temporal smoothing it has settled after the first picture of a change.

A pass reads what it needs of a cell outside its list from the tile's flags: far from the mask nothing is near, and wholly in the mask the distance is 0, so nothing is cleared or worked out there. Each workgroup takes one tile and keeps the strip of the rows or columns that its searches cross in shared memory, so that a value is read from memory about 7 times and not 2r + 1 times. At 1x the cells are the pixels.

The width is 2 points and the radius of the closing 12 points. The scene's depth, which the grid already had, is now drawn when the grid is off and something is selected, unless nothing changed.

The radii are small (2 to 4 pixels of line, 12 cells of closing), where the separable passes read about as much as the jump flood and need two passes per distance instead of five or six, and they give the exact distance. The renderer's interface does not change; the engine's `SceneRenderer` gets `pictures_since_change`, read from the count that its settling already keeps.

### Cost

Measured on the Apple M5 at 2560 × 1440, by the clock: the outline's passes alone, 10 at a time, the least of 40 such batches, runs of this outline and of the line before interleaved. "Moving" works the outline out; "still" only draws it again.

| Selection | Pixels to a point | Moving | Still | The line of 2 pixels before |
|---|---|---|---|---|
| The iron gate and a lamp of the demo | 2 | 0.55 ms | 0.07 ms | 2.2 ms |
| The floor and three walls, most of the picture | 2 | 0.42 ms | 0.07 ms | 0.66 ms |
| The iron gate and a lamp of the demo | 1 | 1.5 ms | 0.08 ms | 2.2 ms |
| Nothing | | nothing | nothing | nothing |

At 2 pixels to a point, for the gate, the passes take: tiles and cell mask 0.17 ms, near and lists 0.04, rows and columns 0.30, far cells and closing 0.12, pixels 0.1 to 0.2, drawing 0.03. At 1 pixel to a point the cells are pixels and the closing covers the same area in pixels as at 2 with four times as many cells per point; cells of 2 pixels there were tried and put notches on the gate's spikes (up to 2.2 pixels off), so 1x keeps the pixels.

How the cost came down: the passes over the whole picture took 11 to 17 ms; with tiles, but fragments over every pixel, 2.0 ms; with lists, compute passes and shared memory, 1.5 ms; with the closing on cells and the field read between them, 1.1 ms; with the pixels that the line cannot reach done after reading the field, and the cell mask kept, 0.55 to 0.65 ms.

### The width of the line

The line was first drawn from r + 1 − E alone, E being the distance to the centres of the pixels further than r from the mask. Those lie from r to r + 1 out, and only on edges along the rows or columns at r + 1: elsewhere E reads up to a pixel too little, and the line came out about half a pixel thinner on every slanted or curved edge, with its inner edge where it should be. Measured across the line on the gate's top at 2 pixels to a point (where it should be 4 pixels): 3.54 pixels on edges within 15 degrees of the rows, 3.42 between 15 and 30; on the walls' edges along the rows, 2.87 in both versions (hidden parts are fainter). The distance to the mask has no such error: the line drawn from it is 4.05 and 4.11 pixels wide there, and as wide as before along the rows. At 1 pixel to a point the line of r + 1 − E was 1.39 pixels wide across an edge at 20 degrees, and is within a third of a pixel of 2 now (`req_editor_240_the_line_is_two_points_wide_on_a_slanted_edge`); on the gate's top at 1x, 2.00 pixels within 15 degrees of the rows and 1.81 between 15 and 30, where r + 1 − E gave 1.61 and 1.38. The inner edge is where it was in every column and row that the line meets the mask (a shift of 0.00 pixels on average, none of half a pixel); the outer edge is 0.2 to 0.4 pixels further out on the gate, which is the half pixel that was missing.

### The cells against the pixels

At 2 pixels to a point, of about 12,000 pixels of the line around the gate and the lamp, the distance from each to the nearest pixel of the line of the closing at the pixels is at most 1 pixel, and 2 pixels for 2 of them; there are no steps. Before the field was read between the cells, as a yes or no for each cell, the arcs across closed gaps were in steps of 2 pixels. Where the closing fills the corner between a spike and the rail, the arc is a little tighter than at the pixels.

## Consequences

- One line around the selection, the inside and the gaps narrower than 24 points as the picture shows them; a gate seen from close enough that its gaps are wider than that has a line along each bar again.
- The line is as wide in points at any density of the screen.
- A hidden part of the selection has a fainter line.
- Five textures of the cells' size, one of the picture's size (32 bits each), the tiles' flags and lists, and a second depth texture, for the shape of the selection apart from the scene's depth.
- Wider lines or a larger closing would make the jump flood the better choice; the passes then change, and nothing else.
- The cost while the view moves is in proportion to the area within the radius of the selection; while it is still, it is that of drawing the line.
- A selected model that moved by itself while the renderer has settled would keep its last outline. The editor's renderer runs no systems of the game (`SceneRenderer::read_world`), so nothing in its scene moves by itself; a renderer that did would have to restart its settling when it does.
