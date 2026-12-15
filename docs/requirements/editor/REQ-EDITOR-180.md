# REQ-EDITOR-180: The grid reaches the horizon, and its lines never shimmer

| Field | Value |
|---|---|
| ID | REQ-EDITOR-180 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issues #747 and #817; REQ-EDITOR-170; `docs/decisions/ADR-0071-the-grid-worked-out-for-each-pixel.md` |
| Crates | `vibe-editor` |

## Requirement

The grid of the viewport SHALL have no edge, SHALL draw no line finer than a pixel, and SHALL replace lines that would lie closer together than a few pixels by the lines ten times as far apart, so that it reaches the horizon and does not shimmer when the camera moves.

## Rationale

The camera starts 2 metres above the ground with the horizon in the upper quarter of the picture (REQ-EDITOR-170). The grid was a square of 100 metres made of lines of the GPU, one pixel wide and not smoothed, that faded out over its last 5 metres. From the start view its edge lay 1.5 to 2 degrees below the horizon, so a band of bare ground, 3 to 5 % of the picture's height, lay between the grid and the horizon. Before that edge the lines of every metre were closer together than the pixels, and the far part of the grid made a moving pattern of its own (moiré) when the camera moved.

The ways to draw a grid without an edge and without that pattern are known from the filtering of procedural textures:

- **Lines worked out for each pixel.** Each pixel finds where its ray meets the plane of the grid, and how much of the pixel the nearest line covers, from the rate at which the plane's coordinates change across the screen (the screen-space derivatives). This is the filtered pulse train (Apodaca and Gritz, *Advanced RenderMan*, 1999; Quilez, "Filterable procedurals"). A line is drawn at least one pixel wide; one meant to be finer is drawn fainter instead, so that it keeps its share of light (Persson, "Phone-wire AA", 2011; Golus, "The Best Darn Grid Shader (Yet)", 2023). The plane can be a large mesh or a triangle that covers the picture; the latter has no edge at all.
- **Steps of detail.** Where the lines of a step come closer together than a few pixels, they fade out and those of the next step, ten times as far apart, take their place, with the fraction of the decade of a pixel's size on the plane as the weight, as a level of a mipmap is chosen (Williams, "Pyramidal Parametrics", SIGGRAPH 1983).
- **The horizon.** Close to the horizon one pixel covers more of the plane than its derivatives can tell. There the lines are replaced by the average colour that they cover, so the grid reaches the horizon as an even tone and not as a pattern; it fades with how flat the plane is seen.

Lines of the GPU (the old way) cannot be narrowed below a pixel or faded by their density, and a mesh of lines always has an edge.

## Acceptance criteria

1. From the start view (REQ-EDITOR-170), every row of the picture below the horizon has the grid, up to 2 pixels from the horizon, and no row above it.
2. Nothing shimmers: when the camera turns by a tenth of a pixel, no pixel below the horizon changes by more than a tenth of the contrast of an axis line (24 levels, summed over red, green and blue), and the last rows before the horizon are even. This holds from the start view and from 17 centimetres above the ground looking 1 degree down, at 1 and 2 pixels to a point.
3. Seen from close, the lines of every metre are drawn; seen from far, only the lines of every ten metres are, and the picture between them is even.
4. The line of the X axis is red and that of the Z axis blue, in the colours of the axes of the theme; in a view of X and Y, the line of the Y axis is green.
5. In perspective the grid lies in the plane Y = 0. An orthographic view lays it across the axis the camera looks along most: Top and Bottom on Y = 0, Front and Back on Z = 0, Right and Left on X = 0.
6. Lines are at least one pixel wide, and as wide in points at 2 pixels to a point as at 1.
7. The grid is hidden by what stands above its plane and seen on what lies in it, in both projections. In orthographic projection it counts 2 millimetres nearer than it is: in the Top and Front views a box whose face is 1 centimetre above the plane hides the grid. Where a floor's face lies in the plane, the lines are drawn over it with no gaps, in perspective and in orthographic projection from 10 and 65 metres.

## Verification

GPU tests with no window in `crates/vibe-editor/tests/viewport_renderer/grid.rs` and unit tests in `crates/vibe-editor/src/grid.rs`, named `req_editor_180_*`. A test measures what the grid adds to each pixel as the difference between the picture with the grid and without it.

| Criterion | Test |
|---|---|
| 1 | `req_editor_180_the_grid_reaches_the_horizon`, at 1 and 2 pixels to a point |
| 2 | `req_editor_180_nothing_shimmers_near_the_horizon`: the largest change of a pixel over four turns of a tenth of a pixel, and the mean second difference along the rows next to the horizon. The grid of lines of the GPU that came before changed a pixel by 169 levels |
| 3 | `req_editor_180_minor_lines_give_way_to_major_lines`, from above in orthographic projection at 10 and 400 metres |
| 4 | `req_editor_180_the_axes_have_their_colours`, `req_editor_180_a_view_from_the_front_has_the_grid_facing_it`, and `req_editor_071_the_grid_has_the_same_colour_in_any_light` |
| 5 | `req_editor_180_the_plane_faces_an_orthographic_view`, `req_editor_180_a_view_from_the_front_has_the_grid_facing_it` |
| 6 | `req_editor_180_no_line_is_finer_than_a_pixel` |
| 7 | `req_editor_180_a_box_above_the_plane_hides_the_grid_in_orthographic_views`, `req_editor_180_a_floor_in_the_plane_shows_the_whole_grid`, and the unit test `req_editor_180_the_grid_is_lifted_by_millimetres_in_orthographic_projection` |

Inspection: screenshots of the real editor at 1x and 2x, from the start view of a new scene and of the demo project, and in the orthographic views.

## Notes

The grid is drawn by the editor into the engine's finished picture, as before (REQ-EDITOR-071). It writes the depth of the point it shows, so that a mesh in front of it hides it, and lies in front of the sky beyond the camera's far plane.

The depth is taken a little nearer, so that a floor in the plane does not hide the grid where the two depths round differently. In perspective the margin is 0.2 % of the distance, because the precision of the depth falls with the square of the distance. In orthographic projection the depth is linear in the distance and as precise near as far, and the margin is 2 millimetres. It was the same share of the depth's range as in perspective, which an orthographic view spreads over the 1,020 metres between its near and far planes: 20 centimetres, so that a manhole cover and the curbs of the demo's courtyard showed the grid across them in the Top view (issue #817). The rays of an orthographic view were already parallel to the view.
