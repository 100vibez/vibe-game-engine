# REQ-RND-083: The Wireframe view draws the edges of the triangles, on every backend

| Field | Value |
|---|---|
| ID | REQ-RND-083 |
| Area | Rendering |
| Priority | Low |
| Status | Accepted |
| Source | Issue #705, found in #668; `docs/editor/design.md`, "Viewport"; REQ-EDITOR-145, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/705#issuecomment-7897071976) |
| Crates | `vibe-renderer` |

## Requirement

The renderer SHALL have a view, Wireframe, that draws the edges of the triangles of the meshes that the frame draws over the picture of the Unlit view (REQ-RND-082), the same on every backend that the engine runs on.

## Rationale

How finely a mesh is made, where its triangles are long and thin, and whether a model has the detail that was meant are seen in its triangles and not in its picture. The design of the editor names Wireframe for this. Drawing triangles as lines (`wgpu::PolygonMode::Line`) is not in WebGPU. In `wgpu` it is the native feature `POLYGON_MODE_LINE`, which the engine's device never enables (`crates/vibe-renderer/src/context.rs`, `request_device`).

## Acceptance criteria

1. **The edges.** Each edge of each triangle of a solid mesh, and of a transparent mesh when transparent objects are drawn, is drawn as a line where it is seen.
   - **Width.** Measured across the line at a render size equal to the display's, a line covers at least 1 and at most 2 pixels.
   - **Hiding.** An edge behind a nearer solid surface is not drawn. A hole of a surface with an alpha cutoff, and a transparent surface, hide no edge.
   - **Back faces.** The edges of a face that the picture does not draw, as the back of a one-sided material, are not drawn.
   - **Holes.** The edges of a triangle with holes from an alpha cutoff are drawn whole, as they are edges of the mesh.
   - **Transparent objects off.** With `Transparent::None`, the setting of a 2D frame, transparent meshes have no lines.
2. **Under the lines.** Between the lines, the view is the picture of the Unlit view.
3. **Seen on every surface.** A line is seen over a surface of any colour. The contrast is that of relative luminance, (L1 + 0.05) / (L2 + 0.05), with L1 the brighter of the two. It is measured between the pixel at the middle of a line and the surface 3 pixels beside it, at the display's size. Over black, white, middle grey, red, green and blue surfaces, it is at least 3:1. The colours of the line are chosen at G3.
4. **Sprites and texts.** Sprites and texts in the world are drawn as in the Unlit view, without lines of their own. They cover the lines behind them where they cover the mesh in the picture, and are hidden by nearer solid surfaces as in the picture.
5. **An ordinary device.** The view is drawn with the device that the engine makes today, which never enables drawing triangles as lines (`wgpu::Features::POLYGON_MODE_LINE`; `crates/vibe-renderer/src/context.rs:318-321`), even where the adapter has it.
   - It needs no feature or limit that the device does not already ask for.
   - If G3 also implements a second way, the two pictures are compared with a tolerance stated in the test.
   - The engine does not run in a browser yet (tracker #86, step 12). No run in a browser is claimed.
6. **The same places.** The lines are at the same places of the screen as the triangles in the picture (REQ-RND-007), with perspective and orthographic cameras, at every render size, and with the fixed view of a game (ADR-0077; for pixel art, ADR-0043). With another render size or a fixed view, the scaled output is checked only for place.
7. **A frame without 3D objects.** With the surface "none" (REQ-RND-043), there are no solid objects and no lines of them. Transparent meshes have their edges when transparent objects are drawn, and none with `RenderConfig::for_2d`.
8. **Only when chosen.**
   - A frame without the view has no pass, shader, pipeline or buffer of it.
   - While the view is shown, a frame of a scene that does not change creates no GPU objects (REQ-RND-035).
   - The default configuration, its pictures and the counts of its work stay as they were.

## Verification

Pictures are tested in `crates/vibe-engine/tests/render_features/debug_views.rs`, and the passes of the frame in `crates/vibe-renderer/src/pipeline_builder.rs`.

| Criterion | How |
|---|---|
| 1 | A cube and a plane of known triangles: line pixels along each projected edge, 1 to 2 pixels across, and none inside the faces. An edge behind a wall is not drawn; one behind a hole of a cutout and one behind a transparent quad are. A one-sided quad seen from the back has no lines. A triangle with an alpha cutoff has its whole edges. With `Transparent::None`, a transparent mesh has no lines |
| 2 | Between the lines, the pixels of the Unlit view of the same scene |
| 3 | Quads of the six colours, each one surface of one colour: the line sampled on the inner diagonal of each quad, well away from its corners and from other edges, against the surface 3 pixels beside it. The ratio puts the brighter relative luminance first; at least 3:1 |
| 4 | A sprite and a text in the world: as in the Unlit view, with no line pixels of their own. A sprite in front of a mesh covers its lines; one behind a solid wall is hidden |
| 5 | The tests of this table run with the engine's own device, and its features and limits are checked to be those of today. A second way, if one is implemented, is compared within the stated tolerance |
| 6 | The lines of an object at the pixels of its edges in the picture, with both cameras, two render sizes and a fixed view |
| 7 | The surface "none" with transparent objects drawn, and a solid and a transparent mesh: lines only on the transparent one. `RenderConfig::for_2d`: no lines |
| 8 | The test `only_the_chosen_debug_view_is_in_the_frame` with the view; the counts of a frame of a still scene with the view; `scripts/same_pictures.sh` and `vibe-benchmark counts --check tools/benchmark/counts.json` for the default configuration |

## Notes

The view serves the editor's view mode, REQ-EDITOR-298.

Left to G3:
- how the lines are drawn. Issue #705 sets the direction: edges from the barycentric coordinates of each triangle in a shader, which every backend can draw. G3 starts from it;
- what data the mesh needs for it, and how its memory and time are bounded;
- whether `DebugVisualization` gets a new value, which is a change of public API and needs an accepted decision record;
- whether the view is a technique under ADR-0005. It does not define a part of the picture of a game.

No run on WebGPU in a browser is claimed.
