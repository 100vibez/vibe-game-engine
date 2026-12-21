# ADR-0146: Material and triangle views in the viewport

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1206) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-RND-082](../requirements/rendering/REQ-RND-082.md), [REQ-RND-083](../requirements/rendering/REQ-RND-083.md), [REQ-EDITOR-298](../requirements/editor/REQ-EDITOR-298.md), issue #705 |

## Context

An artist checking a material needs its stored colour even in a scene with no light. Checking the triangles also requires the edges inside a flat face. Both checks need the same projection, draw lists, holes and occlusion as the scene. The device does not request support for drawing polygons as lines.

## Options considered

- Read the base colour from the deferred targets. This needs another path for forward rendering and for transparent objects.
- Draw a separate line mesh or duplicate vertices with triangle corner attributes. Both need new mesh data, including for changing meshes. Drawing in polygon line mode would require an optional device feature.
- Draw the material again and read each indexed triangle in its original order. This adds work while inspecting the scene and shares its geometry with the ordinary picture.

## Decision

Add `Unlit` and `Wireframe` to `DebugVisualization` and the editor's `ViewMode`. Lit remains the default. The editor applies the mode to a copy of the project settings. Play continues to display the game's frames. These are inspection views outside the choice of techniques for the game picture in [ADR-0005](ADR-0005-choosing-rendering-techniques.md).

After lighting, replace the picture before sprites and world text. Keep the scene depth. Clear to linear grey 0.125 and draw the visible base colours with the material texture coordinates, cutoff and linear alpha blend in camera order. Use unit exposure and omit the tone curve, glow and smoothing that would change the colours. Keep the output scaling and fixed view. Draw sprites and text with their own colours and depth rules.

For Wireframe, copy this colour target once. Read the position and index buffers as storage, one vertex per index. Assign one barycentric coordinate to each corner and interpolate in screen space. Divide each coordinate by the length of its screen gradient to get the distance to the edge in pixels. Draw the inner pixel of each edge, including across cutoff holes, with the original face culling and depth test. Use black where the copied luminance is at least 0.18 and white elsewhere. At the threshold the contrast ratios are 4.6 and about 4.57.

## Consequences and verification

Exhaustive matches on either public enum need two more arms. No new project setting, scene property or device feature is required. The existing mesh buffers also allow storage reads. The wire shader must follow the vertex stride and index format. Each frame looks up bindings for every resident mesh. If either buffer exceeds the device's storage binding limit, keep the base colour, omit that mesh's edges and warn once per pass instance.

Both views retain the ordinary scene work and add a material draw per batch. Wireframe adds one more draw per batch and a retained RGBA16Float picture (8 bytes per render pixel, about 15.8 MiB at 1920 × 1080). No second copy of the mesh is needed. The passes and their pipelines are built only for the chosen view.

Check colours, edge placement, coverage and contrast with the renderer pictures. Check the graph and counts with the views off and on. Exercise the menu, overlays, Play and return to Lit in the editor tests listed in the three requirements.
