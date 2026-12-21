# ADR-0108: The colliders of a tile layer are the outline of its solid tiles, one collider for each line of the grid, made by `vibe-engine` behind a feature

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#884) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-PHYS-029. Issue #845, decision 6 of [ADR-0014](ADR-0014-2d-games.md) ("colliders from tiles") |

## Context

Checked on `develop` at f3e40225:

- A layer of a tile map is one entity with a `TileLayer` ([ADR-0081](ADR-0081-tile-maps.md)), in `vibe-engine`. Its tiles are a `TileGrid` asset of `vibe-assets`; `TileLayer::set_tile` keeps the changes of the game in the component, in a list shared between copies (`Arc`), and `TileLayer::tile` reads a tile with them.
- `vibe-physics-2d` is the source of `vibe-physics` built for 2D ([ADR-0079](ADR-0079-physics-in-2d-beside-3d.md)). It depends on `vibe-core` only. `vibe-engine` depends on `vibe-core`, `vibe-renderer`, `vibe-input`, `vibe-physics`, `vibe-audio`, `vibe-assets`, `vibe-scene` and `vibe-text`, and not on `vibe-physics-2d`, so that a 3D game does not build `rapier2d` (decision 4.1 of ADR-0079).
- The 2D shapes are `Box`, `Circle`, `Capsule`, `ConvexPolygon`, `Segment` and `Triangle`. There is no shape of several parts.
- `examples/platformer` made the colliders itself, once: the solid tiles of a row that touch were one box, and a box grew down while the row below had the same columns (`blocks` in `examples/platformer/src/level.rs`). Its 444 solid tiles were 21 boxes. A changed tile changed the picture, not the colliders.
- A child is put into the `Children` of its parent by a hook that looks through the list first (`push_once` in `crates/vibe-ecs/src/hierarchy.rs`), so making n children of one entity costs n² / 2 comparisons.

### Seams

A collider that ends where the next one starts, on a floor or a wall, makes a step that a body can catch on: the library makes a contact with the side of the next collider before the body overlaps it. Measured with `tile_collider_cost` (`crates/vibe-engine/src/tile_colliders/tests/cost.rs`): a box of 10 × 14 pixels of the character of the platformer (0.625 × 0.875 units), without friction and with its rotation locked, pushed to the right over a floor of 40 tiles at y = 0, under a gravity of 30; how many of the steps it moved less than 90% of the way its speed asks for.

| Floor | 6 a second | 15 a second | 30 a second |
|---|---|---|---|
| The outline of the tiles: one piece | 0 | 0 | 0 |
| A box for each tile | 0 | 120 of 120: stops at x = 1 | 60 of 60: stops at x = 1 |
| Boxes of 16 tiles | 0 | 60 of 120: stops at x = 16 | 30 of 60: stops at x = 16 |
| A segment for each tile | 0 | 120 of 120 | 60 of 60 |
| One collider of a segment for each tile | 0 | 120 of 120 | 60 of 60 |

Measured once more with a probe in the tests of `vibe-physics-2d`, which is not kept: the library's compound shape of a box for each tile stops the body as a box for each tile does, also with the flag of the library that is to fix the edges inside a compound. A wall of a box for each tile stops a body that falls along it while it is pushed against the wall, at the first seam below it. A capsule in place of the box is not stopped, but is thrown up by up to 0.17 units at a seam. A segment holds a falling box, and circles of radius 0.1 and 0.02, at up to 320 units a second (5.3 units in a step): the library makes contacts before the body reaches it, so a segment is not thinner than a box for a body that falls onto it.

So no two colliders may meet along a straight stretch of a floor, a ceiling or a wall.

## Options considered

### 1. Where the code lives

1. **In `vibe-engine`, behind an additive feature `physics-2d`** that turns on an optional dependency on `vibe-physics-2d`. The code reads `TileLayer` and its changes and makes components of the 2D crate. A game that wants it turns the feature on; a game without it builds what it builds today. `--all-features`, as CI builds, builds it, and builds `vibe-physics-2d` already.
2. **In `vibe-physics-2d`, a component that takes a grid of booleans.** The physics crate cannot see `TileLayer` (it is in `vibe-engine`, which depends on `vibe-physics`, built from the same source), so something that sees both still copies the tiles and the changes of the game into it: the game, or `vibe-engine`, which is option 1 again. The code would be in `crates/vibe-physics/src` under `cfg(dim2)`.
3. **`vibe-physics-2d` depends on `vibe-assets` and reads `TileGrid`.** It sees the file, not the changes of `set_tile`, which are in the component of `vibe-engine`.
4. **A new crate** that depends on `vibe-engine` and `vibe-physics-2d`: a member of the workspace more (the root `Cargo.toml`) for one component and one system.
5. **Each game makes them**, as today.

### 2. Which tiles are solid

1. **All tiles of a layer that has the component.** A map is several layers already, one for each file (ADR-0081); a game puts its solid tiles into a layer of their own, as the ground of the platformer is.
2. **Each cell of the sheet says whether it is solid**, in a table of the sheet, as ADR-0081 foresaw for properties of tiles. A change of the format of sheets and of `vibe-assets`, and colliders that change when a sheet is read again. It can come later on top of 1: a layer with the component, and a sheet that leaves some cells out.
3. **A list of solid cells in the component.** It repeats in each layer what belongs to the sheet.

### 3. The shape

Measured with `tile_collider_cost` on two maps of 256 × 256 tiles: "level", hills of ground with caves and platforms in the air (22,037 solid tiles), and "noise", each tile solid at random with one chance in two (32,583). A test build (`opt-level` 1 for the engine, 2 for the libraries), Intel Core i7-9700K, the lowest of three runs. "Making" is the frame in which the engine makes the entities; "taking" the next one, in which the physics makes its colliders; "200 balls" a frame with 200 circles lying on the map. Milliseconds.

| Shape | Map | Colliders | Making | Taking | 200 balls | Change of one tile |
|---|---|---|---|---|---|---|
| Boxes of rows, grown down | level | 418 | | 0.37 | 0.045 | 1.05 to 1.6 to join the whole map again, and the boxes that differ |
| Boxes of rows, grown down | noise | 15,161 | | 15.0 | 0.145 | the same |
| Boxes of rows in blocks of 16 × 16 | level, noise | 681, 15,766 | | | | the boxes of one block |
| Outline, an entity for each piece | level | 1,342 | 3.4 | 1.9 | 0.075 | 0.19 |
| Outline, an entity for each piece | noise | 49,764 | 421 | 83 | 0.59 | 1.9 |
| **Outline, a collider for each line** | level | 263 (1,342 pieces) | 2.2 | 0.52 | 0.045 | 0.17 |
| **Outline, a collider for each line** | noise | 514 (49,764 pieces) | 3.4 | 9.6 | 0.049 | 0.21 |

A frame without the map takes 0.005 ms. "Change of one tile" is the median of 60 frames with the step and the 200 balls, in each of which one tile, at a place that looks random, became solid or empty. The rows of option 4 are of one run of the same test with the code of option 4, before it became option 5; the others are the lowest of three runs. The boxes were made by the test itself, so they have no time of making.

1. **Boxes, as the platformer made them.** Solid, and the top row of a box is a whole run of solid tiles of its row, so floors and ceilings have no seams. Walls have: where rows of other lengths meet a wall, each row is a box of its own, and a body that falls along the wall stops at the first seam. Joining is greedy over the whole grid, so a change of a tile can change the boxes below it down to the bottom; the remake joins the whole layer again (1 to 1.6 ms) and compares.
2. **Boxes in blocks of 16 × 16 tiles**, as the renderer cuts a layer. A change remakes one block, but every floor has a seam every 16 tiles, where a body stops at 15 a second.
3. **One compound collider for the layer.** The same seams, also with the flag of the library for inner edges; a change builds the whole compound again; the 2D crate has no such shape.
4. **The outline, an entity for each straight piece** (`ColliderShape::Segment`). No seams: a floor is one piece as long as it goes straight. A change touches only the four lines around the tile. But a map with many small holes has many pieces: 49,764 children of one entity took 421 ms to make, most of it in the hierarchy, and 83 ms for the physics.
5. **The outline, one collider for each line of the grid**, with the pieces on that line (a new shape of the 2D crate, `ColliderShape::Segments`, which is the polyline of the library). The same pieces as 4, so no seams, and at most rows + columns + 2 colliders: 514 for 256 × 256 tiles, whatever is in them. The 444 tiles of the platformer are 68 pieces in 42 colliders.

The outline is thin: a body that is put wholly inside the solid tiles is not pushed out, and one that is partly inside is pushed out to the nearer side. A body that falls onto it is held as by a box (see Seams).

### 4. What is made again when a tile changes

1. **The four lines of the grid around each tile that became solid or empty.** The pieces of a line depend on the two rows or columns beside it only, so the pieces of those lines are found again (a line is at most as long as the grid) and compared with what the line has: the collider of the line gets the new shape in place, is made, or is removed. The result is the one of making the whole layer again; a tile that changes to another solid tile changes nothing. The changed tiles are found by comparing the list of changes of the layer with the one that the colliders show, as the renderer does.
2. **The whole layer again**: 3.4 + 9.6 ms for the noise map, in each frame with a change.

When the file of the tiles, the size of a tile, the friction or the `Transform` of the layer change, everything is made again.

## Decision

**Recommendation: 1.1, 2.1, 3.5 and 4.1.** Implemented in the same branch:

- `vibe-engine` has the feature `physics-2d` and the optional dependency on `vibe-physics-2d`. With it, `TileColliders` (a component with `friction`) and `TileCollidersPlugin` (a system in the phase `Derive`, after the assets are loaded, so that it sees in the same frame the tiles that the game set in `Update`). The colliders are children of the layer, with an identity `Transform` and no body; their segments are in the plane of the layer, so the physics places them with the layer.
- `vibe-physics-2d` has `ColliderShape::Segments { segments }`. With no segments it gives no collider and a warning, as other shapes that cannot be built do (REQ-PHYS-012).
- `examples/platformer` puts `TileColliders` on its ground and lets the character in once the tiles of the ground are loaded; `blocks` and its tests are gone.

`Cargo.lock` gets the dependency of `vibe-engine` on `vibe-physics-2d`. It is the one new dependency between crates of the workspace: `vibe-engine` → `vibe-physics-2d`, optional, in the direction that `vibe-engine` → `vibe-physics` already has.

## Consequences

- A game with tiles that are solid turns on a feature and adds two plugins, the physics in 2D and `TileCollidersPlugin`. A 3D game builds nothing more.
- A floor, a ceiling or a wall is one piece as long as it is straight, so a body slides along it without catching, also after the game changed tiles on it.
- A frame in which one tile changes costs about 0.12 to 0.16 ms more than one without a change; it grows with the length of a line of the grid, not with the number of tiles. Making the colliders of a map of 256 × 256 tiles costs a few milliseconds in the frame in which its tiles are loaded, and up to about 10 ms for the physics in the next.
- A layer has up to rows + columns + 2 children.
- `TileColliders` is not in the component registry, as no 2D physics component is yet: a scene file cannot give a layer colliders.
- The colliders are placed with the layer and its parents when they are made. A layer whose own `Transform` changes gets them again; a parent of the layer that moves later does not move them, as for any collider of a child ([Physics](../systems/physics.md), "Not working yet").
- The renderer does not change: the counts of `tools/benchmark/counts.json` and the pictures stay.

## Public names

For the maintainer to choose. An alternative is in brackets where there is a real one.

- `vibe-engine`: the feature `physics-2d` (`tile-colliders`); `TileColliders` (`SolidTiles`) with `friction` and `with_friction`; `TileCollidersPlugin`.
- `vibe-physics-2d`: `ColliderShape::Segments { segments }` (`Polyline`, `Lines`).

## Not decided here

- Which cells of a sheet are solid, and properties of tiles in general.
- Platforms that are solid only from above, and tiles with a slope.
- 2D physics components, `TileColliders` with them, in scene files and the editor.
