# ADR-0227: How open the sky is lies in blocks of cells around the camera

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-29 |
| Serves | [REQ-RND-156](../requirements/rendering/REQ-RND-156.md), issue #1660 |

## Context

Without light probes the sky lights every surface as if nothing stood over it. In a measured scene the shade of a cut and of a wood was about four times as bright as in the picture it was made after. The light probes know what hides the sky, but there they took the frame from 7.2 to 14.8 ms while they measured and to 9.7 ms at rest. On a drive they always measure. They also know nothing of the inside of a thing that moves.

What is needed has to work for a route of any length, for a phone at the lowest level, and without a wait when a part of the world comes in.

## Options considered

1. **Baked into the models**, a number at each corner of a mesh. Costs nothing to read. A model that stands in several places needs one for each, and nothing changes when a thing moves.
2. **From the picture**, like ambient occlusion with a wide reach. It knows nothing of what is outside the picture or behind something, and that is where most of what hides the sky is.
3. **A volume around the camera**, read by every surface. The same for all models, for forward and for deferred lighting, and for things that move through it.

And for what makes the volume: rays on the GPU in the frame, or rays on the processor beside it.

## Decision

Option 3, made on the processor.

- **Blocks.** The world is divided into blocks of 16 × 16 × 16 cells on a fixed lattice. A block follows from the triangles within 128 m alone. It knows nothing of the camera, the sun or the sky. The same function gives the same bytes each time, so that a block can be stored in a pack (#1676).
- **Windows.** Cells of several sizes lie around the camera, 4 × 2 × 4 blocks of each: 1 m and 4 m for `Low`, 0.5 m as well for `Medium`, and 0.25 m as well for `High` and `Ultra`. A block keeps its place in the texture while the camera moves. All windows share one texture of 0.56 MB for each size.
- **A cell** has four numbers of eight bits: the part of all directions that is open, and the mean of the open directions. 128 rays find them. A cell inside of a wall takes the numbers of the nearest free place. Where no triangle is near, only every third cell is made and the others follow from them.
- **Masks.** A ray goes through a card of leaves weakened by the mean alpha of its picture.
- **Reading.** A surface reads the cells three quarters of a cell in front of it. The matt light of the sky is taken times the open part around the normal. For the mirrored light the four numbers are read as a cap of open sky, and a smooth surface also asks three places along the mirrored ray, but not at `Low`.
- **What hides the sky** sends back the light of middle grey under the sky that the place sees.
- **Threads**, a quarter of the cores and at most four, make the blocks: wide cells first, near ones first. A block fades in within 0.4 s, and until then the next wider cells are read. The first picture waits for the widest cells.
- **Changes.** A thing that comes, goes or begins to move makes only those blocks anew that it can shade.

## Consequences

- The setting `sky_openness` chooses the level. It is off by default, and then nothing of this is in the frame or in the shader.
- A block takes about 50 ms on one core of an Apple M5, over ground with 400,000 triangles. At 72 km/h `Medium` needs some 32 blocks a second. This is calculated and too much for a phone until blocks come from a pack.
- Four numbers cannot tell a slit from a wide opening. The matt light is up to 14 % of the full sky off, under a span that is open on both sides most of all.
- What is smaller than a cell is not seen. A parapet of 0.55 m needs `High`.
- The triangles are those of the simplified meshes that the probes use.
- A thing that moves takes the light of the place where it is, and does not darken the ground under it. This is left to ambient occlusion.
- Only light of the sky is weakened. Light of the sun that bounces is not there, as before.
