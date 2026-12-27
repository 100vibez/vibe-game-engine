# ADR-0191: A large scene has light probes at the surfaces around the camera

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1570 on 2026-12-27 |
| Date | 2026-12-27 |
| Serves | [REQ-RND-110](../requirements/rendering/REQ-RND-110.md), issues #1462 and #1455 |
| Changes | [ADR-0100](ADR-0100-a-probe-grid-follows-the-view-into-the-scene.md): its limit "Then only the sky lights it, as if it stood in the open". The first criterion of [REQ-RND-069](../requirements/rendering/REQ-RND-069.md) |

## Context

The grid of a large scene is 52.5 m wide and stands around the camera. A closed room farther away than 26 m had the full light of the sky: 2,538 cd/m² in a hall that should be black. Inside the grid the probes are 2.5 m apart, and a room beside a patch of sun was 41 to 88 % too bright.

## Decision

**Where the grid follows the camera, there are also probes at the surfaces that can be seen from the camera's place, in all directions.** They are read first, the grid after them. Volumes placed by hand still come before both. There is no setting.

- **Cells.** Space is divided into cells, 1 m wide near the camera and twice as wide with each level, at most about 0.16 of their distance. A cell with a surface has a probe at each of its eight corners, and neighbours share theirs.
- **Finding them.** 16,384 rays go from the camera in all directions, in every fourth frame of a movement and 48 times after it: the answer of the GPU is read four frames later. A turn alone needs no new probes. Every second ray is aimed into cells where narrow ones are expected, because even rays find few of them far away.
- **Rooms.** Under a roof a cell is also no wider than 0.34 of the room: the least of its extent along the normal of the surface and along two directions in it. Wider cells stay as something to fall back on. Rays of the probes do not read those, but go on until they find the sky or a place that is known.
- **Probes that count.** Each ray also looks for the corners of its cell. A corner that no surface of the cell sees does not count, nor does a probe behind the surface that is lit.
- **What is not there yet.** New probes count after six rounds of measuring. Until then a place reads the cells beside its own, and only then a wider one or the grid. A wall that comes into view has about the light of the wall beside it.
- **Nothing at once.** Cells come and go by the step that the scene allows bounced light ([ADR-0184](ADR-0184-bounced-light-changes-in-small-steps.md)).
- **An orthographic camera** looks from before the nearest object that it shows: as far as a camera with perspective stands that shows the same height, at most 15 m, and not from behind its near plane. The cells in the middle of its picture are then 2 m wide or less, and its light does not depend on how far away it is (issue #1577). At first it looked from the middle of that object, from where rays find only the inside of it, and the scene had the light of the grid alone.
- **The budget** is 11,616 probes: 3,872 of the grid, and 7,744 for volumes and surfaces together. 1,024 are measured in a frame with 96 rays each, as before.
- **The lattice** of the cells is shifted off whole and half metres, where walls and floors stand.

## Options

- **Nested grids** (three of them, 2.5, 10 and 40 m apart). Counted on paper: beyond the first grid, 74 % of the cross-sections of the hall have no probe inside. Such a grid cannot keep it dark.
- **Blocks of 4 × 4 × 4 probes at surfaces.** 18,432 to 20,864 probes for a town, above the budget; single probes take 6,667 to 9,467 at the same spacing.
- **Light of the sky where a ray finds no probes.** Right with windows, but a closed hall gets 70 cd/m² at 24 m.

## Consequences

All scenes are boxes of 50 % grey. Path traced in Blender (Cycles), 1,024 samples, 32 bounces, nothing clamped or denoised. In cd/m², at 2560 × 1440 on an Apple M5.

The hall of #1462, 6 × 4 × 108 m on a plain, under an even sky of 5,000 cd/m²:

| Place | Path traced, windows | Before | Now | Closed, before | Closed, now |
|---|---|---|---|---|---|
| Board, 12 m | 26.2 | 21.1 | 25.9 (−1 %) | 0.7 | 0.2 |
| Board, 24 m | 27.4 | 31.3 | 26.1 (−5 %) | 0.6 | 0.2 |
| Board, 36 m | 27.6 | 2,538 | 26.8 (−3 %) | 2,538 | 0.2 |
| Board, 48 m | 27.9 | 2,538 | 26.3 (−6 %) | 2,538 | 0.2 |
| Board, 60 m | 29.6 | 2,538 | 28.5 (−4 %) | 2,538 | 0.2 |
| Board, 72 m | 31.0 | 2,538 | 29.1 (−6 %) | 2,538 | 0.2 |
| Board, 84 m | 29.5 | 2,538 | 29.4 (−1 %) | 2,538 | 0.2 |
| Far end, 106 m | 35.8 | 2,538 | 43.1 (+20 %) | 2,538 | 0.2 |

The sunlit room of #1455, 6 × 4 × 24 m, without a volume, at 18 places: 17 are within 23 % of the path-traced light. **One misses the limit of 25 %:** the floor at the dark end has 11.28 in place of 9.00 cd/m², +25.3 %. The wall opposite the patch of sun is 23 % too bright, where it was 88 %.

**Movement.** The largest change of a part of the picture (16 × 9 parts) in one frame, beyond what the movement itself shifts, of 255. The limit is 0.5:

| | The grid alone | Now |
|---|---|---|
| Walk of 5 cm in a frame, hall with windows | | 0.29 |
| The same, closed hall | | 0.26 |
| Jump of 1.2 m, closed hall of 60 × 30 × 240 m | 251 | 0 |
| The same with windows | 136 | 0.31 |
| Turn and tilt of 0.25° in a frame, 20 m above a land with 400 houses | 8.5 | 0.13 |

A jump in the hall with windows changes one part by 1.49 in one frame and by 0.99 in another. The pictures show why: the horizon, and then the bright underside, come into view at the top of a window as the eye passes its height. The light of the walls stays.

A walk along a closed corridor changed a part by up to 25.8 without taking the movement out; now it changes nothing.

**Time**, whole frames at rest, 200 frames in turns with the state before, three rounds, while other programs were at work:

| Scene | Before | Now |
|---|---|---|
| Hall with windows | 5.84, 5.69, 6.11 ms | 6.12, 6.01, 6.03 ms |
| Sunlit room | 6.82, 6.74, 6.68 ms | 7.15, 7.19, 7.71 ms |
| Open floor of 2,000 m with a pillar | 6.94, 6.78, 6.86 ms | 7.21, 7.07, 7.87 ms |

That is 0.3 to 0.5 ms more, and in two noisy rounds 1.0. On a walk a frame takes about 1.5 ms more than at rest, against 0.8 ms with the grid alone. In every fourth frame the CPU needs 1.1 ms to bring together what the rays found, and the table of the cells, 0.7 MB, goes to the GPU. In its second frame a large scene makes 11 pipelines and 17 textures again, for the shaders that read these probes; no later frame makes any.

**On an RTX 2080 SUPER**, 2560 × 1440, the commit before (c7a462cb) and this change (5db211b4) in turns, six rounds of 200 frames at rest and two on a walk of 2.5 cm a frame. The GPU time of all passes of a frame; the clock of the card was 1950 to 1980 MHz. The hall is that of #1462; the room and the floor were built for this measurement:

| Scene | At rest, before | At rest, now | On a walk, before | On a walk, now |
|---|---|---|---|---|
| Hall with windows | 1.54 to 1.56 ms | 1.55 to 1.61 ms | 1.53 to 1.55 ms | 2.25 to 2.26 ms |
| Sunlit room of 8 × 4 × 12 m | 1.46 to 1.48 ms | 1.47 to 1.48 ms | 1.46 to 1.48 ms | 1.47 to 1.48 ms |
| Open floor of 2,000 m with a pillar | 0.89 to 0.90 ms | 1.07 to 1.11 ms | 0.90 to 0.91 ms | 1.61 ms |

That is nothing to 0.2 ms more at rest and 0.7 ms more on a walk, in the pass that measures these probes. The room has one grid and none of them. By the clock of the processor a frame is 0.01 to 0.3 ms longer at rest and 0.8 to 0.9 ms on a walk.

**A new place**, 60 m away in the same hall: four of five spots have their final light within 10 % in the first 20 frames, the fifth after 40. With the grid alone it took up to 220. The probes rest after 1,050 to 1,440 frames in place of 600. In a new scene of the editor, with its ground, the picture rests after 1,884 to 1,905 frames, about half a minute at 60 frames a second. With all probes in use it can take 2,000.

**Memory.** Computed from the sizes of the buffers: a scene whose grid follows the camera takes 54 MB more for probes and 0.7 MB for the table of the cells. A smaller scene takes nothing more.

### The foot of a pillar

REQ-RND-069 asked that the light at the foot of a pillar, as a part of the light 0.6 m above, be at least 92 % of the same part under the sky alone. The path tracer gives 88 % at the worst place: correct light cannot pass. The criterion now compares with the path-traced shares, within 25 % both ways as everywhere here. This has 78 to 113 % of them.

With the fault of #843 put back by hand, the grid alone has 48 % and fails. With probes at surfaces the same fault does not show at the foot of the pillar any more, because their lattice does not lie in the floor. Five other picture tests fail with it.

## Limits

- Streets covered by roofs can need up to twice the budget. The far narrow cells are then missing, and wider ones light those places.
- Walls stay a little blotchy at rest where the light comes from a small, bright window far away.
- The light in the air has the edge and the height of the grid as before (#1510, #1511).
- An orthographic camera whose place of looking lies inside a large body, as a hill, finds only that body. The rest has the light of the grid.
- Not measured: the time in a browser, 3840 × 2160, and a town.

## Sources

No new paper was opened for this. The method for the light of a probe is that of [ADR-0097](ADR-0097-every-probe-of-the-cell-counts.md), and the choice of cells follows from the counts and measurements above.
