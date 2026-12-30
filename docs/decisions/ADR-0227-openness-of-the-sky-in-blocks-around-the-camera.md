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

- **Blocks.** The world is divided into blocks of 16 × 16 × 16 cells on a fixed lattice. What it knows of the sky follows from the triangles within 128 m alone. The light that comes back also depends on the direction of the sun, and on what stands within another 128 m towards it, because that can shade the wall that sends the light. It knows nothing of the camera. The same function gives the same bytes each time, so that a block can be stored in a pack (#1676).
- **Windows.** Cells of several sizes lie around the camera, 4 × 2 × 4 blocks of each: 1 m and 4 m for `Low`, 0.5 m as well for `Medium`, and 0.25 m as well for `High` and `Ultra`. A block keeps its place in the texture while the camera moves. All windows share one texture and one buffer, calculated at 4.4 MB for `Low`, 6.5 MB for `Medium` and 12.9 MB for `High` and `Ultra`. That is the memory of the GPU alone, without the triangles, the tree and the blocks in the making on the processor.
- **A cell** has four numbers of eight bits: the part of all directions that is open, and the mean of the open directions. 128 rays find them, and 256 at `High` and `Ultra`. A cell inside of a wall takes the numbers of the nearest free place. Where no triangle is near, only every third cell is made and the others follow from them.
- **Mirrored light.** A cell also has one bit for each ray that goes up: whether it reaches the sky. These are 64 at `Low` and `Medium`, and 128 at `High` and `Ultra`. Four numbers smear a narrow strip of sky, which a wet road mirrors.
- **Light of the sun that comes back.** Where a ray meets a thing, one more ray asks whether the sun lights it. Its colour gives the light that comes back, once. A cell keeps its brightness and its mean direction in four numbers, and all cells share one colour. When the sun has turned by a degree, the blocks are made again.
- **Order.** What a ray finds follows from the distance of the things alone. The nearest wall ends it, only cards in front of that wall weaken it, and they are counted by their distance. A tree over the triangles has another order when something far away comes or goes, and a block that is not made again then has to be the same as a fresh one.
- **Masks.** A ray goes through a card of leaves weakened by the part of its picture that the mask draws: the pixels whose alpha, times that of the material, is not below the cutoff. A texture keeps for each alpha how many of its pixels have at least as much. It is the part of the whole picture, also where a mesh shows only a piece of it. On the edge that two triangles of a card share, one of them has the ray. A card that draws nothing is left out. The bit of a ray cannot hold a part: of eight cells beside one another as many have it set as the card lets through, in even steps. So a smooth surface mirrors the right part on average. At one place it is typically 0.16 of the full sky off (calculated for 4,000 places), because almost one ray of one cell decides there; two bits for each ray would double the buffer and what the shader reads (#1706).
- **Reading.** A surface reads the cells three quarters of a cell in front of it. The matt light of the sky is taken times the open part around the normal. For the mirrored light a smooth surface weighs the five bits that are nearest to the mirrored ray, in four cells beside one another and, near the border of two layers, in eight; the roughness sets how sharply. From a roughness of 0.35 to 0.5 this passes into the four numbers, read as a cap of open sky.
- **What hides the sky** sends back the light of the sun that falls on it, and that of middle grey under the sky that the place sees.
- **Where a size ends.** Narrow cells pass into wider ones over 2 cells, along x and z at 22 cells from the camera. A window has at least as many on each side, and at the most 42. Its edge jumps by a block when it moves on, and a band at the edge jumped with it. Up and down the band is still at the edge.
- **Threads**, a quarter of the cores and at most four, make the blocks: wide cells first, near ones first. A block that was not there before fades in within 0.4 s, or while the camera goes 8 of its cells, whichever is sooner, and until then the next wider cells are read. With the time alone a closed tunnel showed up to 0.12 of the open sky at 60 m/s and up to 0.22 at 80 m/s. A block that is made again takes the place of the old one at once, so the light can jump there (#1684).
- **Cuts.** At the start, and when the camera goes more than 16 m in a frame, the picture waits for all of the widest cells and for the next narrower ones within 8 m of the camera, and all cores make them. Else a room would have the light of the full sky for a moment. A block that was made for an older scene, and that a change has touched since, is forgotten at a cut, and the things of the scene are prepared at once. Else a room that comes with the cut would have the full sky of the empty place before it. So one frame after a cut is long: on an Apple M5 with 400,000 triangles 0.25 to 0.56 s at `Low`, 0.28 to 0.65 s at `Medium` and 0.58 to 1.36 s at `High`, in eight cuts at each level. Another camera of the same car is no cut. In the frame after a wait it takes 64 m, because the clock tells of up to 250 ms, in which a fast car goes farther than 16 m, and each wait would else be the reason for the next one. There is no call yet by which a game asks for the blocks ahead of a cut (#1688). On a drive only `High` and `Ultra` wait, when the widest cells are missing within 32 m to the side or 16 m up or down, which began between 30 and 40 m/s in the same scene.
- **Stand-ins.** At `Low` and `Medium` a drive does not wait. A place of the widest window without its block shows the nearest cells of a block beside it that is there, and its own block takes that place at once when it comes. For this the processor keeps the blocks of the widest window, some 2 to 3 MB (calculated). At `High` the same was tried and left a bend of the road too bright on the last 50 m of a drive at 60 m/s, so there the picture waits.
- **Thin surfaces** read the cells a second time for their far side, from that side: a leaf hides the sky behind it from the cells in front of it.
- **Changes.** A thing that comes, goes, begins to move or gets another colour, mask or detail makes only those blocks anew that it can shade or whose light of the sun it can change.
- **A clear coat** reads the cells for its own mirrored direction and its own roughness, not those of the surface below it.

## Consequences

- The setting `sky_openness` chooses the level. It is off by default, and then nothing of this is in the frame or in the shader. It has to stay off in every game with a cabin that is driven, until a thing that moves has a volume of its own.
- Blocks come slowly where much stands around the camera. In a measured scene with 400,000 triangles, two threads of an Apple M5 needed 2 to 4 s after a start until every block was there at `Low`, 6 to 11 s for `Medium` and 21 to 33 s for `High`. At 72 km/h `Medium` needs some 32 blocks a second (calculated), which is several times more than they make. Until a block comes, the next wider cells are read. The lasting answer is blocks from a pack (#1676).
- Four numbers cannot tell a slit from a wide opening. The matt light is up to 14 % of the full sky off, under a span that is open on both sides most of all.
- One of 64 bits stands for a cone of about 10° around its ray. Against 8,192 rays from the same place, in 2,200 flat directions of a measured scene, the part of the sky within 10° of the mirrored ray is 0.07 off on average and by more than 0.31 in one direction of twenty. This was calculated outside the engine, with a width of the weights close to the one that is used. An even grid of 8 × 8 directions was worse (0.10), and 128 bits are better (0.05). In the engine a ray that passes 5° beside the edge of a span still gets 0.42 of the sky from 64 bits, and 0.17 from 128.
- What is smaller than a cell is not seen. A parapet of 0.55 m needs `High`.
- The triangles are those of the simplified meshes that the probes use.
- A thing that moves takes the light of the place where it is, and does not darken the ground under it. This was left to ambient occlusion, which cannot do it: it reads the picture, and no camera sees the underside of a body. [ADR-0234](ADR-0234-the-shade-of-a-body-from-boxes.md) gives such a body boxes for it.
- **A thing that moves does not darken its own inside.** The rays leave it out while it moves. A closed room was measured with 0.00 of the light of the sky at rest. Soon after it began to drive this became 1.00 within one frame, and 0.00 again about 0.6 s after it stopped. The answer is a small volume in the space of the thing, made once from its own mesh and multiplied with this one. It is not built.
- Only matt light comes back. The glare of the sun on a wet or smooth wall is left out, and in place of the light of the sky on the wall there is a flat grey. So such a wall is too dark in a mirror: on one wet rock in a measured scene, glare was 52 % of the light towards the mirror and the light of the sky 24 %. The matt light of the sun, 20 %, was given as 0.053 where the picture had 0.047. Glare in a cell is #1683.
- Light of the sun comes back once, from things within 128 m, and in one colour for all cells. Lamps send none back. A stored block holds the light that comes back for one sun, and all else for every sun.
