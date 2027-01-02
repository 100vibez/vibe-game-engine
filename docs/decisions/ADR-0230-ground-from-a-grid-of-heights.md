# ADR-0230: Ground is a grid of heights in tiles, drawn in rings around the eye and stood on as one collider a level

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-29 |
| Serves | [REQ-RND-161](../requirements/rendering/REQ-RND-161.md), [REQ-RND-162](../requirements/rendering/REQ-RND-162.md), [REQ-PHYS-046](../requirements/physics/REQ-PHYS-046.md), [REQ-ASSET-045](../requirements/assets/REQ-ASSET-045.md), the first part of issue #1620 |

## Context

The engine had no ground of its own. A route or a valley was a set of models: too coarse near the road or too heavy far from it, without far mountains, and with holes where no model stood. The four games that the engine is built for need ground from under the wheels to the horizon: a road through a valley of four kilometres, and an open world.

What draws the ground has to leave the rest as it is: a frame in which nothing is made creates no GPU objects, shadow maps of still things are kept from frame to frame, and every level of hardware down to the GPU of a phone and the web has a form that it can draw.

## Options considered

**How the ground is given**

1. **A grid of heights at several spacings, in tiles of plain numbers**, made by a tool outside the engine. Any tool can write it, it is read in parts, and its sums can be checked.
2. **A model.** It is what the engine had.
3. **A volume.** Overhangs and caves, at many times the memory and the work; a road in a valley needs neither.

**How it is drawn**

1. **Square pieces of one small grid of triangles, in rings around the eye**, each ring with posts twice as far apart; towards the far side of its ring every second post slides onto the post before it. One index buffer, no vertex buffer, nothing is stitched.
2. **A fixed mesh for each tile and level, with skirts** that hang down and hide the cracks. Simple, but the levels jump, and skirts are seen from the side and in shadow maps.
3. **Tessellation on the GPU.** Not in WebGPU.

**How a body stands on it**

1. **The physics library's shape for a grid of heights**, with the engine's own search for casts.
2. **Triangles made in code.** A body hops at their edges (issue #1709).

## Decision

Option 1 in all three.

- **The folder** is that of [REQ-ASSET-045](../requirements/assets/REQ-ASSET-045.md): one grid of posts in the space of the engine, levels four times apart with the finest first, tiles of one count of cells at every level, heights as codes of 16 bits between a lowest and a highest height, a far colour for each post, and for the finest level the distance to the edge of a road.
- **Pieces and rings.** A piece has G by G cells. Ring k has posts 2^k times the finest spacing apart and reaches twice as far as ring k - 1; the finest ring reaches a little over two sides of a piece, which is the least at which a piece has the shape of the next ring wherever it meets one. A piece of ring k reads the tile level `min(k / 2, the widest)`. Where the ring inside begins, or has no heights, a piece is drawn as quarters. The distance is that on the plan, so a mountain does not change the rings.
- **The slide** takes the last 15 % of the reach of a ring. At both ends a corner is at a post to the last bit.
- **Where a level ends inside a wider one** the corners of a piece along that side lie only on the posts of the level that the piece beyond the side reads. That is the finest level with a tile there: the next wider one, or one further up where two or more levels end at one line. This is a property of the reader: heights in whole codes do not lie on the line between two wider posts to the last bit, so a file that keeps that rule as well as numbers can would still have left a gap of a pixel. A folder need not keep the rule at all. A corner is not moved out of its tile, so the piece beyond can be as many levels wider as there are levels whose spacing fits in a side of a tile: one with tiles of 4 cells, two from 16 cells, three from 64 cells.
- **A piece that cannot be seen is not drawn**, and neither is anything in its place. It is judged by the lowest and the highest height of its tile, so those of a tile hold the heights of the finer tiles under it: a crest of fine posts that no wider post has would else be lost with the wide piece that stands for it. They are made once, when the terrain goes to the GPU.
- **On the GPU** the heights are a texture of whole numbers of 16 bits with one layer a tile and four posts of its neighbours around each, read by the place of a texel in the vertex shader. Formats of 16 bits that a sampler can filter are not in the core of WebGPU; whole numbers are, also in the vertex shader of a phone. The far colour is a filtered texture with smaller sizes made on the CPU. The road is a texture of signed whole numbers, read and blended by hand in the pixel shader, which leaves out the ground further than 100 mm inside the paved part.
- **The normal** is made at each corner from the heights around it at the spacing of its ring, and slides to that of the next ring with the corner.
- **Both sides are drawn with the normal of the upper side.** A triangle that is almost gone at the far side of its ring can lie turned over on its neighbours, and with a normal of its own side it was a dark speck.
- **The maps of the sun** have the ground as pieces of ONE ring for each map: the finest of which eight in a row cover the map. Nothing slides in them. A map is kept for the terrain, the ring and the detail of the picture that it was drawn with: a change of the level of quality draws it again, also where the ring stays, because the picture then has its finest posts to another distance. **Where the picture has posts of another spacing than the map**, a fine brow in the map can stand before the wall that the picture shows, and would shade a wall that the sun shines on. There the map has the ground deeper than it lies, along the light, by two cells of the wider spacing; where both have the same spacing it lies where it is. The spacing of the picture is that of its ring there, and no finer than the terrain has posts: near the eye over ground with wide posts alone both have those, and nothing is moved. Where a map has the posts of a level, a piece that lies partly under finer tiles is drawn as its four quarters, of which each has a finer tile over all of it or none. The corners on the line between two quarters are there twice, one of each, so the ground is deeper up to that line and not beyond it. Which places those are depends on the eye, which may go a tenth of the reach of the map from where it was before the map is drawn again; the places are chosen so that they are right for every eye in between.
- **The collider** is one grid of the physics library for each level, with the cells cut out where the level has no tile or a finer level has one. Casts use the engine's own search over the triangles ([REQ-PHYS-046](../requirements/physics/REQ-PHYS-046.md)); the cells have the diagonal that is drawn.
- **The spacing of the collider is not a level of quality.** A level may change the picture, never where a wall stands: what a car hits is the same on every device. The collider has the finest posts of the folder on every machine. A game may give a terrain a wider collider (`Terrain::collider_step`); that is a choice of the game for all who play it, and the settings of the project do not have it.
- **A terrain is a component** that names the folder. The folder says where the ground lies.

## Levels

| Quality | Cells along a piece | The finest posts reach | A cell at the far side of its ring, at 1080 lines and 60 degrees, by arithmetic |
|---|---|---|---|
| Ultra | 64 | 3 sides of a piece | 5 pixels |
| High, the default | 64 | 2.03 sides | 7 pixels |
| Medium | 32 | 2.03 sides | 14 pixels |
| Low, written with the GPU of a phone in mind | 16 | 2.03 sides | 29 pixels |

Every level uses the same shader and the same files. A piece is never wider than half a tile.

A fixed mesh for each tile with skirts, which the plan of this work named as the cheapest form, is not built. The pieces of Low need nothing that the core of WebGPU does not have, and at 16 cells their posts are four times as far apart as those of High at the same distance; whether a phone needs less than that is not known before one is measured, and none was.

## Consequences

- The ground of a valley of 4 km by 4 km, with posts 0.25 m apart for 832 m by 640 m along the road and 1, 4 and 16 m apart around it (165 tiles, 168 MB as files), is drawn with 219,000 to 326,000 triangles in three draw calls.
- Shadow maps of the sun that are kept stay valid while the eye moves over the ground.
- A terrain adds no GPU object in a frame after the one that reads it.
- The colour near the eye is the far colour, one colour a post: materials near the eye are the next part of issue #1620.
- A near-vertical face is a row of long triangles between two rows of posts. Rock faces and walls stay models that stand in front of it.

## Measured

Release build, 1920 by 1080, a desktop card of 2019 with 8 GB, the valley above, the settings of a new project at the level High, the ground alone under a sun of 13 degrees, four eyes (three seats on the road, one 300 m above it); the same frame without the ground beside it.

| | With the ground | Without |
|---|---|---|
| A frame, median of 300 | 3.27, 3.79, 3.82 and 4.57 ms | 2.29, 2.30, 2.73 and 2.71 ms |
| The pass of the surfaces | 0.32 to 0.44 ms | |
| The maps of the sun | 0.09 to 0.17 ms | |
| The maps of the ground on the GPU | 88.6 MB | 0 |
| Memory of the process after the first frame | 477 MB | 328 MB |
| Until the first frame | 2.4 s | 0.5 s |

The levels, the same build, valley, eyes and settings with only the level of the ground changed, each a run of its own:

| Level | Triangles in a frame | A frame, median of 300 | The pass of the surfaces |
|---|---|---|---|
| Low | 15,266 to 27,426 | 3.05 to 4.26 ms | 0.25 to 0.32 ms |
| Medium | 57,890 to 98,850 | 3.09 to 4.31 ms | 0.34 to 0.39 ms |
| High | 219,170 to 325,666 | 3.18 to 4.52 ms | 0.40 to 0.47 ms |
| Ultra | 335,906 to 487,458 | 3.18 to 4.55 ms | 0.41 to 0.50 ms |

The triangles are those of the whole frame, with the ground in the maps of the sun. On this card a level changes the frame by less than 0.3 ms while the triangles differ twenty times: what a level saves is to be seen on the hardware that it is written for, which was not measured. Every level holds the same 88.6 MB of maps on the GPU.

The memory of the process, counted by the allocator of a program without a GPU (`ground-memory` of the benchmark tool), the same valley:

| | |
|---|---|
| The four colliders | 65.9 MB, of them the one of the 0.25 m posts 50.5 MB with what physics keeps of it |
| The numbers of the folder that the engine keeps | 72.8 MB |
| The most while the terrain is made | 165.9 MB |
| Read and made, without the GPU | 0.44 to 0.53 s |

So the ground costs about 139 MB of the memory of the process today, besides 88.6 MB on the card.

**Why the collider keeps the finest posts.** With every second post left out, the collider of the fine level would hold 12.6 MB in place of 50.5 MB. Of the 6.39 million posts that would be left out, the median lies 13.5 mm off the triangles of the rest and 99 of 100 under 132 mm. Within 6 m of the edge of the road the median is 1.5 mm, but one post of a hundred is more than 0.85 m off and one of a thousand more than 1.65 m: the feet and the tops of the steep faces beside the road move by up to a quarter of a metre on the plan. A kart of 190 kg that coasts at 15 m/s along 49 m of the bed of the road does not tell the two apart: every wheel has ground on both, the body rises or falls at most 6.8 mm and 6.6 mm in a step, the two bodies are never more than 2.9 mm apart in height, and a step of physics takes 0.034 ms against 0.023 ms. The faces beside the road are what a car hits, so the posts stay.

**Heights in whole steps under a low sun.** A code of 3 mm with posts 0.25 m apart could show as bands in the light where smooth ground lies under a low sun. Measured in a picture test with a code as coarse against its posts (6 mm at 0.5 m), smooth ground with a slope and a swell, and a sun 13 degrees over the horizon along the slope, against the same ground with heights that are not in such steps: from a seat 999 of 1,000 pixels of the ground are within 0.79 % of the brightness and the mean difference is 0.13 %, from above 0.86 % and 0.05 %. A step of a picture of 8 bits at a middle grey is 0.78 %. So there are no bands, and the slope stays what the neighbouring posts give.

**A surface 10 mm from the ground.** The road and what else is laid on the ground lie a little over or under it. A strip 10 mm over level ground and one 10 mm under it, measured in a picture test: from a seat 1.2 m over the ground the first hides the ground and the second is hidden at every distance out to 260 m. From an eye that looks down from 30 m and 60 m as well. From 120 m above the strip under the ground shows through it, and from 240 m the one over it has holes too. The depth of a frame has 32 bits as a float, with the near side at 0 and the camera's nearest distance at 0.1 m: by arithmetic its steps are about 2 mm at 60 m and 9 mm at 120 m, and what has the same depth as something drawn before it is not drawn. Solid objects are drawn before the ground. That is a limit of every surface of the renderer and not of the ground alone (issue #1724).

**Pale patches on the far hills.** In the pictures of the valley some far slopes are pale grey-blue beside brown and green ones, which looked like a mirror of the sky at a flat angle. It is not: the picture of the ground alone is the same to the last bit with screen reflections switched off and with reflection probes switched off (the ground is rougher than the limit above which no reflection ray is sent), the patches stay with ambient occlusion, local exposure and bloom off, and they stay at the same places under a sun of 60 degrees. They are the far colour of the folder where its layer of rock has the most weight.

Not measured: a phone; the web; and what reading whole numbers by the place of a texel costs against a filtered format of 16 bits where a desktop has one.

## Limits that are stated and not hidden

- The folder is read whole, in the frame in which the entity appears: 1.9 s for the valley. Reading tiles as the eye comes near is a later part.
- The engine keeps the numbers of the folder in memory after the GPU and the colliders have them: 72.8 MB for the valley, which nothing reads again as long as the terrain stays. It is to be freed before the first run on a phone (its own issue).
- Seen from more than about 60 m straight above, a surface that lies 10 mm under or over the ground is not told from it everywhere (see what was measured). From a seat it is, out to 260 m at least.
- One terrain is drawn in a scene. The place, the turn and the scale of its entity are not read.
- A level that ends against one that is more levels wider than its tiles allow (see the decision) keeps a gap at that border. With tiles of 128 cells that is a level four or more levels wider, with posts 256 times as far apart; a folder of four levels, as the valley is, has none.
- Where a level ends against one that is two or more levels wider, the normal along that border is made from the heights as far as the four posts around a tile reach, not from those at the spacing of the level beyond. The light may show such a border as a faint line; it was not measured.
- The ground is drawn where surfaces are lit after they are drawn, which is how every level draws by default. It is not drawn with `Surface::Forward`, and it is not in the shadow maps of lamps, in what reflection probes capture, in the mirrored view of water or in what bounced light is traced against.
- Where the picture has wider posts than the map of the sun, or is about to have them, the ground does not shade what lies less than two cells behind it along the light: 8 m where the posts are 4 m apart. Bodies shade it as everywhere.
- The maps of the sun reach as far as the shadows of the sun are set to reach. Beyond that the ground throws no shadow, which from high up under a low sun is most of the picture.
- Where the colliders of two levels meet, a body with flat sides that crosses at an angle can hop (up to 146 mm in the trial); a ball, a cast and a wheel are clean there. It is in [REQ-PHYS-046](../requirements/physics/REQ-PHYS-046.md) and is issue #1718.
