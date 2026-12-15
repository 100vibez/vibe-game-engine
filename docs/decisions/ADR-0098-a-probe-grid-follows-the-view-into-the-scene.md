# ADR-0098: The probe grid of a large scene stays around the camera while the camera is in the scene, and otherwise lies where the view comes down into it

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-066, REQ-RND-020. Issue #838, found in #835 (pull request #837) |

## Context

Checked on `develop` at 050cb914:

- `ProbeGrid::for_scene` (`gi/grid.rs`) spreads at most 4096 probes over the scene, at most 2.5 m apart. A scene that needs more gets a grid of 22 × 8 × 22 probes 2.5 m apart, 52.5 m wide and 17.5 m high, that follows the camera: `follow` puts its middle on `PassResources::camera_position`, rounded to whole cells, in every frame. Cells keep their places in the buffers while the grid moves (`cell_of_probe`, `probe_common.wgsl`), as in a ring buffer.
- A surface outside the grid gets no light from the probes, and the light of the probes fades out over the last half cell (`trust` in `light_from_probes`, `probes.wgsl`). Then only the sky lights it, as if it stood in the open.
- Whenever the grid moved, `IndirectLightPass::run` called `Schedule::restart`: a new epoch. A probe of a new epoch counts at most 4 of its earlier measurements (`SAMPLES_AFTER_CHANGE` in `probe_update.wgsl`), so every move of the grid by one cell threw away what all 3872 probes had averaged, and every probe became as noisy as after 4 measurements again.
- The editor places an orthographic camera 20 m behind its distance from the point it looks at (REQ-EDITOR-144, criterion 4). Its position says nothing about what it shows: it shows the same from anywhere along its view axis. The cascades of the sun had the same problem and are centred where the view of an orthographic camera meets the scene (`cascade_center`, `csm/cascade.rs`; REQ-RND-006, criterion 5).

The floor of a new scene of the editor (#823) is a slab of 2000 × 0.1 × 2000 m. With a pillar of 4 × 6 × 4 m on it, sun and sky, the shade of the pillar measures 0.0326 seen from 8 m above, where the floor is in the grid, and 0.0379 from 15 m above, as with the sky alone (`probe_grid.rs`, before this change). From 15 m above, the lowest layer of the grid is at 6.25 m.

## Research

Sources read:

- **Majercik, Marrs, Spjut, McGuire 2021**, JCGT 10(2), sections 7.2 and 7.3 (read in the arXiv version 2009.10796). Section 7.2, infinite scrolling: "Our window begins centered on the camera"; when the camera moves further from the middle than the distance between two probes, a plane of probes appears ahead and the one furthest behind disappears, kept in a fixed circular buffer; probes that have just appeared have a state of their own so that their averaging can be set apart. Section 7.3: volumes of decreasing resolution "cascade out from the camera", axis-aligned and nested; a point takes the densest volume that contains it, and its weight falls off linearly from 1 to 0 over the last cell; blending can pop with volumes locked to the camera. Coarser volumes measured less often are not described.
- **The documentation of the DDGI volumes of the RTXGI SDK** (`docs/DDGIVolume.md`, read on GitHub): an infinite scrolling volume is placed as close as it can be to a scroll anchor, which it recommends to set to "the camera view or a player character". When it scrolls, "only the planes of probes on the edges of the volume" are cleared; all inner probes keep their light and distances. How a volume should be placed for a camera that is not in the world it shows is not discussed.
- **Clipmaps**: Tanner, Migdal and Jones 1998 (SIGGRAPH), Losasso and Hoppe 2004 (SIGGRAPH), and Panteleev 2014 (GTC talk on voxel global illumination) centre nested levels on the viewer, update them toroidally, and keep what stays valid when the viewer moves; the voxel talk uses 3 to 5 levels. These were *not* read again for this record; they are named for the general practice only.
- No source read covers a camera high above the world or an orthographic camera far behind what it shows. All of them place the volume around a camera or a player who stands in the world that is lit. That has a property a game needs: turning the camera does not move the volume, so looking around costs no measuring and changes no light.

## Options considered

1. **Where the view axis meets the scene, for every camera**, as the cascades of an orthographic camera. It covers what the view centres on. For a player who looks at a hill 300 m away, it takes the grid away from the ground at the player's feet, which fills the lower half of the picture, and every turn of the camera moves the grid and measures it again. Rejected for a camera in the scene.
2. **Around the camera, clamped into the box of the scene.** Turning moves nothing. A camera high above a flat scene gets a grid that comes down to the ground below it. It does not help an orthographic Front view far back, and an editor's overview from 60 m up at 45 degrees looks at ground 60 m away, outside a grid 52.5 m wide around the ground below the camera.
3. **Around the camera while it is in the scene; otherwise where the view line comes into the scene; always clamped into the box of the scene** (chosen). The start of the line is the camera, or for an orthographic camera where its view meets the scene (`cascade_center`). Option 2 where the camera is in the scene, option 1 where it is not.
4. **Cascades of grids** (Majercik et al. 2021, section 7.3; clipmaps): grids 2.5 m, 10 m, 40 m apart around the same place. The whole width of a high overview would have light from probes. Each level needs its own 22 MB of probe memory and pictures, measuring while the camera moves grows with the levels, surfaces between two levels read both, and the shaders, the schedule and the uniform change. This is the published way for open worlds and is left for a later issue. The placement of this record carries over: it places the finest level.
5. **A flatter, wider grid for a flat scene** (for example 26 × 6 × 26 for a floor with a pillar). More of the ground fits, but objects that move are not in the box of the scene, and a character or a vehicle above the still scene would leave the grid. Rejected.

## Decision

Option 3, in `gi/follow.rs`:

- **The box of grids allowed.** On each axis on which the scene is shorter than the grid, the grid holds all of it with one probe beyond it on each side; on each axis on which the scene is longer, the grid lies inside it with one probe to spare on each side. In whole cells, so that the margin of one probe stays after rounding. A surface of the scene is then always at least one cell inside the grid, where the probes count fully.
- **The view line.** It begins at the camera; for an orthographic camera at `cascade_center`, the place on its view axis at the depth of the nearest middle of an object that it shows, as for the shadows of the sun. It goes in the direction of the view.
- **Placement.** The middle of the grid is the start of the line if a grid there is allowed: a camera in the scene, which keeps the grid around itself whichever way it turns, as in DDGI. Otherwise it is the place where the line comes into the box of allowed middles; if the line misses it, the start of the line. Then the grid is clamped into the allowed box.
- **Moving.** The grid stays while the place that the view asks for is less than one cell from it on an axis, as in section 7.2 of Majercik et al. 2021, so that a camera about one border between cells does not move it back and forth.
- **Measuring after a move.** `Schedule::resume`: measuring goes on without a new epoch. Probes whose cells came into the grid begin anew, because their places belonged to other cells (`update_state`); all others keep what they measured, as in the SDK. Only a change of the light or of the scene starts a new epoch.

## Consequences

- Seen from above, the shade of the pillar on the 2000 m floor has the light of the probes from 15 m and 60 m in perspective and from an orthographic Top view 150 m back: 0.0326 and 0.0327, against 0.0326 from 8 m and 0.0379 with the sky alone (`probe_grid.rs`, Apple M5). The pillar takes about 14 % of the sky from the shade; the light that bounces from the pillar's sunlit sides shows as a faint brightening of the floor beside them.
- A camera in the scene has the grid where it had it, and turning does not move it. A camera above the scene, or an orthographic one, has it where its view comes down: orbiting around a point keeps the grid still.
- A scene that fits into one grid is not changed.
- While the camera moves, a move of the grid no longer makes all probes noisy again; the cells that came in are measured within four frames.
- Cost: see the measurements in the pull request of issue #838, which this record lists below once measured.
- Limits: a grid is 52.5 m wide. An overview from high up at a slant shows more ground than that; the rest has the light of the sky alone, which on open ground is the light of the probes, and near objects is not (option 4). A camera inside the box of a scene that is taller than the grid, for example 60 m up beside a tower of 100 m, keeps the grid around itself, and the ground below is outside it. Objects that move are not part of the box of the scene.
