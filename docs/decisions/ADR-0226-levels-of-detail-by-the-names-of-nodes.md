# ADR-0226: Levels of detail are nodes of one file, chosen by size on the screen in each frame

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-28 |
| Serves | [REQ-RND-155](../requirements/rendering/REQ-RND-155.md), issue #1670, a part of #1621 |

## Context

Every instance of a model is drawn with all its triangles at any distance. A tree of 135,000 triangles costs the same when it covers the picture and when it covers 40 pixels. A game can choose a coarser file when it loads a place, but not while the camera moves.

Whatever chooses a level has to leave four things as they are: equal things are drawn with one call, shadow maps of still things are kept from frame to frame, a frame in which nothing is made creates no GPU objects, and a scene without levels costs and shows what it did.

## Options considered

**Where the levels are kept**

1. **Nodes of one glTF file**, told apart by the ends of their names. One export, one handle, one set of materials. Names of nodes are in the form of a model in a pack already.
2. **Separate files, tied together by the import settings.** The materials are there once for each file, a part can be missing, and each has a handle that something must hold.
3. **`MSFT_lod`**, an extension of glTF. Exporters of modelling programs do not write it.

**What decides**

1. **The size on the screen.** It holds for every scale of an instance and for a camera that zooms.
2. **The distance.** Each scale and each angle of view needs other numbers.
3. **The error of the shape in pixels.** Better founded, but nobody states it for levels made by hand.

**How one level gives way to the next**

1. **At once.** Free, and seen as a jump.
2. **Both levels for a short time, each in the pixels that the other leaves out.** Costs both levels for that time.
3. **A band of sizes in which both are drawn.** No state, but what stands in the band is drawn twice for as long as it stands there.

## Decision

Option 1 for the place, option 1 for what decides, and option 2 for the change, which the setting can switch off.

- **Names.** A node whose name ends in `_LOD0`, `_LOD1` and so on belongs to that level with all that hangs on it, a node without such an end to every level. Several things in one file may have different numbers of levels: a thing without a node for a coarser level keeps the one before. An empty node draws nothing.
- **Size** is the diameter of the ball around the finest level, as a part of the height of the picture. It is above 1 for a tree that one stands under. `lod_sizes` in the import settings of the file says at which sizes the levels change; one number more says when nothing is drawn.
- **Hysteresis.** The finer level comes back at 15 % more than the size at which it went.
- **The change** takes 0.25 s, and only for a step of one level of a thing in view. The part of the pixels that the new level has is in seven free bits of the number that holds the clear coat, and the shaders of surfaces leave out the others. A solid part is among the surfaces with holes as long as it lasts, so the depth of all others is still written without a shader.
- **The table of objects has every level from the start**, and each list takes the level of its view. A change writes the rows of one thing and makes no table and no GPU object. Equal levels have equal batches.
- **A shadow map of the sun** takes the level of half of the size that the thing has on the map: its radius against the reach of the map. That follows from the map and the thing alone, so a map that is kept shows what a new one would. A thing smaller than a texel of the map is not drawn there.
- **Lamps and reflection probes** choose from their place, without hysteresis.
- **Rays, bounced light, colliders and boxes** have the finest level.

## Levels

| Quality | Changes at | Change-over |
|---|---|---|
| Ultra | 0.7 times the sizes of the model | 0.25 s |
| High, the default | The sizes of the model | 0.25 s |
| Medium | 1.4 times | 0.25 s |
| Low, written with the GPU of a phone in mind | 2 times, so at half of the distance | None: a surface with holes costs a tiled GPU its early depth test |
| Off | Never: the finest is always drawn | |

## Consequences

@COST@

- **Shadows can differ from the shape that is seen**, because the map has a coarser level. A coarse level that lies outside of the finer one can put a shadow on it. Make coarse levels that stay within the finer ones where that is seen.
- **All levels are in the memory of the GPU** as long as the model is.
- **Bounced light of a ray that starts on a coarse level** meets the finest one.
- **What moves while its level changes** has the motion of both levels.
- **The choice is made on the CPU** for every thing with levels in each frame.
- **Not built:** making coarse levels from a fine one, pictures of a thing in place of it (#1621), and loading levels one by one.
