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

- **Names.** A node whose name ends in `_LOD0`, `_LOD1` and so on belongs to that level with all that hangs on it, a node without such an end to every level. There are at most 16 levels, `_LOD0` to `_LOD15`. Several things in one file may have different numbers of levels: a thing without a node for a coarser level keeps the one before. An empty node draws nothing.
- **Size** is the diameter of the ball around the finest level, as a part of the height of the picture. It is above 1 for a tree that one stands under. It is the size that the thing has in the middle of the picture, so turning the camera changes no level. `lod_sizes` in the import settings of the file says at which sizes the levels change; one number more says when nothing is drawn.
- **Hysteresis.** The finer level comes back at 15 % more than the size at which it went.
- **The change** takes 0.25 s, and only for a step of one level of a thing in view. The part of the pixels that the new level has is in seven free bits of the number that holds the clear coat, and the shaders of surfaces leave out the others. The small picture of what glows beside the picture (ADR-0187) is cut the same way, so that glow fades with the level. A solid part is among the surfaces with holes as long as it lasts, so the depth of all others is still written without a shader.
- **The table of objects has every level from the start**, and each list takes the level of its view. A change writes the rows of the things that change and makes no table and no buffer. The first change of all can make the pipeline for surfaces with holes, if nothing has used it yet. Equal levels have equal batches.
- **A shadow map of the sun** takes the level of half of the size that the thing has on the map: its radius against the reach of the map. That follows from the map and the thing alone, so a map that is kept shows what a new one would. A thing smaller than a texel of the map is not drawn there.
- **Lamps and reflection probes** choose from their place, without hysteresis. A probe and a mirrored view draw each thing whole, also while the camera sees it change. The mirrored view of level water follows the choice of the camera and takes a coarser level from there ([ADR-0173](ADR-0173-level-water-mirror.md)), so that it needs no memory of its own. Many trees end with an empty node, for which something else stands from there on. The mirror and the maps of the sun then stay at the last level before it that has a mesh.
- **Rays, bounced light, colliders and boxes** have the finest level that has a mesh. A collider for a mesh that is named can have any level.
- **A picture is not settled** while a level changes, so a viewport that draws only when something is new does not stop in the middle of a change.

## Levels

| Quality | Changes at | Change-over |
|---|---|---|
| Ultra | 0.7 times the sizes of the model | 0.25 s |
| High, the default | The sizes of the model | 0.25 s |
| Medium | 1.4 times | 0.25 s |
| Low, written with the GPU of a phone in mind | 2 times, so at half of the distance | None: a surface with holes costs a tiled GPU its early depth test |
| Off | Never: the finest that has a mesh is always drawn | |

## Consequences

- **Cost.** Measured on an Apple M5 with a release build, without a window, at 1920 × 1080 with the settings of quality Medium, in a corner of a wood of scanned trees whose coarse levels were made by hand:

  | `mesh_levels` | ms a frame | Triangles of a frame | Triangles of the camera | Draw calls of a frame |
  |---|---|---|---|---|
  | Off | 12.83 to 12.90 | 3,675,518 | 3,290,431 | 517 |
  | Ultra | 12.49 to 12.52 | 3,363,523 | 2,978,436 | 523 |
  | High | 12.06 to 12.11 | 3,075,731 | 2,690,644 | 525 |
  | Medium | 12.01 to 12.05 | 3,038,359 | 2,640,461 | 524 |
  | Low | 11.98 to 11.99 | 2,998,264 | 2,608,677 | 520 |

  With the levels chosen by hand for that place the frame takes 12.06 to 12.10 ms and draws 3,099,934 triangles. On a way of 20 m through the wood at 20 m/s, where levels change and shadow maps are drawn again, the mean is 13.56 to 13.62 ms with Off and 13.11 to 13.12 ms with High.

- **Shadows can differ from the shape that is seen**, because the map has a coarser level. A coarse level that lies outside of the finer one can put a shadow on it. Make coarse levels that stay within the finer ones where that is seen.
- **All levels are in the memory of the GPU** as long as the model is.
- **Bounced light of a ray that starts on a coarse level** meets the finest one.
- **A file that has such names already** for another reason is now read as levels, and shows one of them at a time. Off shows the finest.
- **Water with levels of its own**, and everything in the views of materials for debugging, changes at once.
- **The editor picks a thing by its finest level**, also where a coarser one or nothing is drawn.
- **Parts that are seen through** are sorted as one for each material and set of levels. Parts of one file that belong to different numbers of levels are sorted apart, with Off too, so they can be blended in another order than in a file without levels.
- **The choice is made on the CPU** for every thing with levels in each frame.
- **Not built:** making coarse levels from a fine one, pictures of a thing in place of it (#1621), and loading levels one by one.
