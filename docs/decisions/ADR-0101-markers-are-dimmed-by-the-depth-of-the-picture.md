# ADR-0101: The markers of the viewport are dimmed by the depth of the picture, read at points

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#870) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-EDITOR-157 (criterion 4). Issue #850 |

## Context

The viewport draws a marker for each entity that draws nothing (REQ-EDITOR-149): a disc with the icon of its kind, drawn by the Viewport pane with the egui painter over the finished picture. The pane knows no GPU (the shell is tested with `egui_kittest` alone), and it draws a frame's markers before the window draws that frame's picture. The markers were drawn at full strength through walls: the lamps of the next room looked as if they were in front of its wall. The editors of shipped engines test such icons against the depth of the scene and draw the hidden part fainter.

The editor already has the depth of the picture: `SceneRenderer::draw_depth` draws it into a texture of the editor's own at the size of the picture, for the grid and the outline of the selection (REQ-EDITOR-071, ADR-0096), with what hides (transparent things left out) and without the jitter of temporal smoothing.

## Options considered

1. **A ray or a bounds test on the CPU.** For each marker, a ray from the camera to it, tested against the shapes of the meshes (`Shapes`, the triangles that the hit test of a click reads). It needs no GPU and gives the answer in the same frame. But the editor keeps the triangles only of what was clicked or focused: testing the Courtyard's markers would read every model file of the scene into memory on the first frame (about 60 glTF files), the shapes have no hierarchy of bounds, so each ray tests every triangle of every mesh whose box it crosses, and the test does not know a hole that a texture cuts into a material, nor what the renderer leaves out. Boxes alone are cheap but wrong for anything that is not a box: the arcade's roof would hide the lamps under it from the side.
2. **Markers drawn by the GPU with a depth test.** A pass of the window draws the discs and icons as sprites into the picture, testing each fragment against the depth, as the grid is drawn. Exact per pixel, and the hidden part of one disc can be fainter than the rest. But the icons are glyphs of the icon font that egui lays out: the pass would need the font's atlas, the layout of each glyph and the theme's colours outside egui, and the hit test of a click, the order of drawing under the gizmo and the tests of the pane, which read what the pane drew, would move from the pane to the window.
3. **The depth read at points of each marker.** The pane keeps drawing the markers and lists them (`ViewportLink::markers`). After the picture, a compute pass reads the depth at five points of each marker's disc (its centre and four points at 60 % of its radius) into a buffer that is mapped without waiting; the share of points at which the scene is nearer than the marker is how much of it is hidden, and the pane dims the marker by that share from the next frame. A depth texture cannot be copied in part, so the points are read by the pass and not copied.

## Decision

**Option 3**, in `crates/vibe-editor/src/window/marker_depth.rs` and `marker_depth.wgsl`. It uses the depth that the editor already draws, so what hides a marker is what the picture shows, holes of materials and what the renderer leaves out included; the pane and its tests stay without a GPU (without a renderer, nothing is dimmed); and the hit test, the order under the gizmo and the size by distance stay in one place.

- The scene is nearer than a marker at a point when its distance along the view there, found from the depth with the inverse of the view and projection, is smaller than the marker's by more than 5 cm and 1 % of the distance, so that a lamp on a wall is not hidden by the wall.
- The points are read again only when the camera, the scene or the size of the picture changed (`SceneRenderer::pictures_since_change`), when the counts of what the picture draws changed (a model loaded), or when the markers moved on the screen; one reading is in flight at a time, and the window asks for one more frame while it is. The nearest 64 markers are read.
- The depth is drawn for the reading when neither the grid nor the outline drew it in that frame.
- The result is one or two frames late while the camera moves, which a dimmed icon does not show.

### Cost

Measured on the Apple M5 with the demo's Courtyard from the Top view (ten markers), 3200 × 2000 pixels, the camera turning in every frame so that the points are read as often as one reading in flight allows, the grid off so that the reading also draws the depth: 480 frames, three runs each, interleaved, the frame drawn and waited for by the clock.

| | Frame, the three runs | Mean |
|---|---|---|
| Markers shown and read | 9.14, 9.50, 9.82 ms | 9.48 ms |
| Every group of markers hidden (nothing read) | 9.08, 9.61, 9.52 ms | 9.40 ms |

The difference, 0.08 ms, is within the spread of the runs (0.7 ms). While nothing moves, nothing is read. The work of the pane for the markers (which entities have one, their lineage in the scene) is under 0.1 ms of its 0.6 ms.

## Consequences

- `ViewportLink` has a public field `markers` (`MarkerLink`): the markers the pane drew and how much of each is hidden, which the window writes. Tests read the markers there.
- A marker is dimmed by the share of five points, not per pixel: a marker half behind the edge of a wall is dimmed as a whole, by about half.
