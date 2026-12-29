# ADR-0228: The places of a mesh are rows of the table of objects, and a frame works tile by tile

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-29 |
| Serves | [REQ-RND-158](../requirements/rendering/REQ-RND-158.md), issue #1622, a part of #1594 |

## Context

Equal things are drawn with one call. What grows with their number is work on the CPU: every entity with a mesh is read from the world and compared with what the table of objects knows of it, and every object of the table is walked once for each list of a view, in every frame. A plant that draws nothing costs that too. [ADR-0011](ADR-0011-scenes-and-worlds.md) left "instance buffers for scattered content" open.

Whatever carries thousands of plants has to keep what the renderer has: equal things in one call, shadow maps of still things kept from frame to frame, levels of detail by the size on the screen ([ADR-0226](ADR-0226-levels-of-detail-by-the-names-of-nodes.md)), and levels of hardware of which the lowest runs on the GPU of a phone.

## Options considered

**Where a place is kept on the GPU**

1. **A row of the table of objects**, as an object has: its transform and the values of its material, 272 bytes. Every pass that draws the table draws places with the shaders and pipelines that it has.
2. **A small buffer of its own**, 16 to 32 bytes for a place. A tenth of the memory, and a second version of the vertex stage of eight shaders with their pipelines.

**What a frame decides, and for what**

1. **For each place on the CPU.** That is the cost that this record is to remove.
2. **For each place on the GPU**, with a compute pass and draws whose counts the GPU writes. The finest choice. It needs features that the lowest level of hardware cannot count on.
3. **For a tile**, a cube of a fixed side with the places inside it. Coarser: all places of a tile have one level of detail and one count.

**Which places a thinned tile draws**

1. **The first ones in the order of the list.** Whoever makes the list has to order it, and a list that is made again draws other plants.
2. **The first ones by a rank that follows from the place alone.** The same on every machine and in every run, and a place more or less leaves the others.

**How the rows of the visible places reach the shader**

1. **A part of the buffer of visible rows that stays**, one range for each tile. Nothing is uploaded in a frame, and each tile is a draw call of its own.
2. **Written for each list**, four bytes for a place that is drawn. The tiles of a mesh that are at one level of detail are one draw call.

## Decision

Option 1 for the place, option 3 for the choice, option 2 for the rank and option 2 for the rows.

- **`Places`** is a component beside `Mesh`. It holds the places sorted into tiles of 16 m, or of a side that is named, and inside a tile by rank. The sorting is done once, when the component is made.
- **The table** gets a row for each place when it is made, and no object. It gets an object for each part of the mesh in each tile, which stands for all rows of that tile. Parts whose rows would be equal, such as levels of detail with one material, share them.
- **A list** asks each tile what its view draws of it: how many places, the first ones, and which level of detail. It writes that many row numbers. Tiles of the same mesh and material are in the same batch, and that is the batch that single objects of that mesh are in too.
- **The count** falls from all at `near` to none at `far`, by the distance from the view to the box of the tile.
- **The level of detail** of a tile is that of the size that one of its things has where the tile is nearest, with the way back of ADR-0226. It changes from one frame to the next. The change-over of ADR-0226 would write every row of the tile in each of its frames; whether that is worth it is measured with the work on the vertex stage.
- **A shadow map of the sun** draws what a camera in its middle would draw. The maps are made around the camera and made again when it has moved a tenth of their reach, so the places with a shadow are those that the camera draws, but for that tenth. The choice depends on the map alone, so a map that is kept is right. Lamps and probes choose from their own place.
- **Not in the rays.** The places take light as every surface does. They give none and block none in the scene of the rays, and have no colliders.
- **A blended mesh is not drawn at places.** It would have to be sorted place by place in each frame, which is the cost that this record removes.

## Levels

| Quality | Places that there are | Distances | In the shadow maps of the sun |
|---|---|---|---|
| Ultra | all | 1.5 times | yes |
| High, the default | all | as the component says | yes |
| Medium | five eighths of each tile | 0.75 times | yes |
| Low, written with the GPU of a phone in mind | a quarter of each tile | half | no |
| Off | none | | |

The table has only the places that there are at its level, so the lowest level has a quarter of the rows in memory.

## Consequences

- Memory: 272 bytes for a place and material on the GPU, and the same in memory for the copy that the table keeps. 25,600 places of one material are 7 MB each. If that is too much on a phone, the row can be split into what a place has and what a material has without a change of the component.
- A frame uploads four bytes for each place that a list draws. One view may name at most the rows that the GPU binds in one buffer, divided by the lists of a frame: an entity whose places do not fit is left out whole and reported, as one for which the table has no room.
- The table is made again when an entity comes or goes, and then the rows of all places are written again.
- An entity with places that moves makes the table again in every frame in which it moves, and once more when it stops. Places are meant for what stands still. While it moves, its rows have where they stood in the frame before, so they have the motion of an entity on the screen, and its tiles count as moving things: they are not on the shadow maps and in the probes that are kept. Places that are another list, or another part of the same list, begin without motion.
- A tile that stands where it stood, with the same sizes of its levels, keeps the level of detail that the camera drew of it when the table is made again.
- The places of a tile all change their level of detail in the same frame.
- The centre and the reach of the shadows of the sun are fitted to the single objects of the table, not to the tiles.
- Not decided here: the last places of a tile shrinking before they go, wind, and the form of the list in a scene file and a pack. They are the next steps of issue #1622.
