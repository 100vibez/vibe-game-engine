# ADR-0071: The editor's grid is worked out for each pixel, on a plane with no edge

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#758) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-EDITOR-180, REQ-EDITOR-071. Issue #747 |

## Context

The viewport draws a grid over the engine's picture, tested against a depth of the scene that the editor draws for it (ADR-0020). It was a square of 100 metres made of lines of the GPU: one pixel wide, not smoothed, faded over the last 5 metres. Since the camera starts 2 metres above the ground (REQ-EDITOR-170), its edge lies short of the horizon, and its far lines, closer together than the pixels, shimmer when the camera moves (issue #747).

The grid is the editor's own: this choice changes nothing in the renderer and no public interface.

## Options considered

### 1. Lines of the GPU, on a larger square

- Cheap, and what was there.
- A line of the GPU is one pixel wide and is not smoothed. It cannot be drawn fainter where it should be finer than a pixel, so distant lines alias whatever their colour. A larger square still has an edge, only nearer the horizon.

### 2. A texture of the grid on a large mesh, with mipmaps and anisotropic filtering

- The GPU filters the lines, and steps of detail come from the mipmaps.
- The mesh still has an edge, the lines' width in pixels changes with the distance, and the axes and the steps of ten need a texture of their own or a second pass. Filtering at grazing angles is limited by the anisotropy the GPU allows.

### 3. Lines worked out for each pixel, on a triangle that covers the picture

The shader follows each pixel's ray to the plane and works out how much of the pixel the nearest line covers from the screen-space derivatives of the plane's coordinates (the filtered pulse train: Apodaca and Gritz, *Advanced RenderMan*, 1999). A line is never drawn finer than a pixel; one that would be is drawn fainter (Persson, "Phone-wire AA", 2011; Golus, "The Best Darn Grid Shader (Yet)", 2023). Lines that come closer together than a few pixels fade out into those ten times as far apart, weighted by the fraction of the decade of a pixel's size on the plane (Williams, "Pyramidal Parametrics", SIGGRAPH 1983). Near the horizon the lines become the average colour they cover. The shader writes the depth of the point it shows.

- No edge: the plane reaches the horizon at any height of the camera.
- Lines of a constant width in points, smoothed, with no pattern of their own at any distance.
- The same shader draws an orthographic view, and a plane across X or Z for the views from the front and the sides.
- One full-screen pass, and the shader writes its depth, which turns off the early depth test for the grid's pixels. The cost is that of one pass of a simple shader over the viewport.

## Decision

**Option 3**, in `crates/vibe-editor/src/grid.rs` and `crates/vibe-editor/src/shaders/grid.wgsl`.

## Consequences

- The grid of an orthographic view from the front, the back or a side lies across the axis that the camera looks along, not on the ground, which such a view sees edge on (REQ-EDITOR-180, criterion 5).
- The look of the grid is set by a few constants in `grid.rs`: the colours and widths of the lines, the spacing at which minor lines give way, and the band above the horizon where the lines turn into their average.
- A depth of the scene stays needed, as before (ADR-0020).
