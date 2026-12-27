# ADR-0198: The engine divides the long triangles of a built-in shape

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds it is the maintainer's acceptance |
| Date | 2026-12-27 |
| Serves | [REQ-RND-120](../requirements/rendering/REQ-RND-120.md), [REQ-EDITOR-289](../requirements/editor/REQ-EDITOR-289.md), [REQ-EDITOR-180](../requirements/editor/REQ-EDITOR-180.md), issue #1342 |
| Supersedes | Nothing |

## Context

Three tests of the ground of a new scene and of the grid on it failed on an RTX 2080 SUPER and passed on the software driver of the checks and on an Apple M5 (issue #1342). They had three causes, all in how exactly a graphics card computes.

**1. The card places a pixel on a large triangle with an error.** The floor of a new scene is a cube of 2000 m ([REQ-EDITOR-097](../requirements/editor/REQ-EDITOR-097.md)), so its top is two triangles of 2000 m. Its pattern has cells of 20 cm ([ADR-0155](ADR-0155-ground-detail.md)). The test turns the camera by a tenth of a pixel and takes the largest change of the pattern at a pixel, as the sum of three channels of 255, before rounding; the limit is 3. With the floor made smaller, on the card:

| Side of the floor | 640 × 360 | 1280 × 720 | 2560 × 1440 | 3840 × 2160 |
|---|---|---|---|---|
| 300 m | 1.49 | 1.49 | 1.62 | 1.74 |
| 500 m | 1.49 | 1.49 | 1.74 | 3.98 |
| 800 m | 1.49 | 2.74 | 4.11 | 4.11 |
| 1200 m | 3.98 | 4.11 | 4.98 | 5.85 |
| 2000 m | 6.47 | 11.58 | 11.58 | 11.70 |

1.49 is one step of one channel of the stored colour. At 2000 m a pixel went through the whole range of the pattern. A floor of 200 m whose coordinates were moved by 900 m has 1.49: it is the extent of the triangle that counts, not how large the numbers are. The software driver has 1.12 to 1.99 with the floor of 2000 m. So this is not a fault of the pattern: a texture that repeats on such a cube moves in the same way on such a card.

**2. The card does not give the depth of a floor at the horizon to the step.** The grid counts as nearer than its plane by 0.2 % of the distance. In the depth that is 33 steps at a hundred metres and 3 at a kilometre, and in the row under the horizon single pixels of the floor were nearer than the grid, which left gaps in the lines.

**3. The card reads a stored colour less exactly.** The renderer stores the colours of surfaces encoded in 8 bits before it lights them. A shader that reads the 256 values gets, on the card, multiples of 1/512 around the floor's colour of 0.3. So the steps between two stored values are not even on the card: around 0.3 they are 2/512 and 3/512 in turn, where the exact ones are all near 2.25/512. Among the values that the floor and its pattern use, the largest step is 1.40 times the exact one on the card and 0.99 on the software driver.

## Options considered

**For the triangles.**

- **Divide the triangles of built-in shapes in the engine (chosen).** The cause is the extent of a triangle, so shorter triangles remove it for everything that is drawn on the shape: the pattern, textures, and the place and depth that the light uses.
- **Find the place in the shader from the depth of the pixel.** No interpolated coordinate, but the depth is interpolated by the same card with the same kind of error, and one step of the depth is 0.6 m at a kilometre.
- **Find it from the ray of the pixel and the plane of the face.** Exact for the top of a cube. For a triangle that is not level with an axis of its shape it is worse than the interpolation where the view grazes it, and it repairs only the pattern.
- **Divide only the floor of the starter scene.** The scene would hold another kind of mesh, and every other large cube keeps the fault.

**For the grid's depth.** A least lift in steps of the depth (chosen), or the grid deciding by itself from the depth that it reads. The second changes what hides the grid near the camera, where nothing was wrong.

**For the reading of colours.** Storing the colours with an encoding of the renderer's own, read by the shader, would be the same on every card. It changes every picture a little and every pass that reads those colours, and is not part of this record. The test of the pattern's neutral colour measures how even the steps are that the card reads, and allows the larger step where the card has it (below).

## Decision

1. **A built-in shape is drawn with each triangle divided into n × n when its scale makes an edge longer than 128 m.** n is the same for the whole shape, so that two triangles that share an edge get the same points on it: the points are weighted sums of the corners, a corner with the weight 0 adds exactly nothing, and a sum of two does not depend on their order. The length is taken from the longest reach of an edge along each axis of the shape, times the scale of that axis; turning does not count. 128 m is a third of what passes at 3840 × 2160 (a floor of 300 m, with edges of 424 m). The floor of a new scene gets n = 23: 6,348 triangles in place of 12.
2. **n is 64 at most, and a divided shape has 262,144 triangles at most.** A cube with a side of more than about 5.8 km keeps longer triangles.
3. **The shape is divided anew when its scale changes n.** A change of place alone moves the shape as before. The meshes are kept by shape and n.
4. **The grid counts as nearer by not less than 32 steps of the depth in perspective.** With 8 steps the row under the horizon still had gaps on the card, from 12 on none. From about a hundred metres on, the 32 steps are more than the 0.2 %. At a kilometre 32 steps are about 19 m along the ray, which is some centimetres of height where the ground is seen that flat. In orthographic projection nothing changes.
5. **The test of the neutral colour allows three levels between the channels of a pixel where the largest step of the stored colours around the floor's, as the card reads them, is more than 1.2 times the exact step,** and two as before where the steps are even. The three colours are stored a step apart at most; with steps of 3/512 that is 1.37 levels before rounding in place of 1, and up to 3 after both pictures were rounded.

Nothing of a scene's file, of a public type or of the renderer's shaders changes. The division is in `crates/vibe-engine/src/render/mesh_parts.rs`, where the engine makes the meshes of built-in shapes for the card.

## Consequences

- With the change, the test of the turns has 1.49 on the card at all four sizes of the picture with the floor of 2000 m, and the three tests of the issue pass on the card and on the software driver.
- A large built-in shape has more triangles: 529 times as many for the floor of a new scene, in every pass that draws it. A shape with sides under 90 m is drawn as before.
- The picture of a divided shape is that of the shape: the same surface and the same values at each place. Pixels can differ by the rounding of the interpolation.

## Limits

- A model from a file is not divided. Triangles longer than some hundred metres in a model show what is drawn on them unsteadily on such a card.
- A built-in shape that would need more than 64 parts, or more than 262,144 triangles, keeps longer triangles.
- The card's reading of stored colours stays as it is: around a base colour of 0.3 a step is up to 1.4 times the exact one.
- Measured on one card and one driver (RTX 2080 SUPER, driver 615.78.08) and on the software driver. Whether other cards place a pixel on a large triangle more exactly was not measured.
