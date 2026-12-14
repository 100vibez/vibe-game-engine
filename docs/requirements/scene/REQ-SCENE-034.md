# REQ-SCENE-034: The build step puts the content of a world into cells of a grid with levels

| Field | Value |
|---|---|
| ID | REQ-SCENE-034 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

The build step SHALL divide the entities of a world into units that are loaded as one, and SHALL put each unit into one cell of a grid that has levels, by the box of the unit.

## Rationale

The part of a world that is loaded has to be chosen without reading its entities. A grid gives that: the cell of a position is found by arithmetic. One size of cell does not fit everything. A tower has to be there from further away than a flower, and a small cell would load it too late. The cell of an entity is a result of the build and is not written by a person (ADR-0011, line 7).

An entity cannot be loaded without the entity over it: its place in the world comes from the transforms over it, and the hierarchy by id needs the parent (REQ-SCENE-007). So the grid cannot take each entity alone.

## Acceptance criteria

1. The grid lies on the ground: the axes x and z. The height of an entity does not choose its cell.
2. Level 0 has square cells with a side that is a setting of the build. Each level has cells of twice the side of the level under it. The number of levels is a setting. The defaults are stated in the documentation of the settings.
3. The build step looks at each entity that has no parent. An entity is a unit, with every entity under it, when its box with everything under it (REQ-SCENE-033) is no longer on x and on z than the side of a cell of the highest level, and no entity under it is marked (REQ-SCENE-035).
4. An entity that is no unit by criterion 3 is always loaded, alone. Each entity directly under it is looked at in the same way.
5. So the entity over a unit, when there is one, is always loaded, and no entity is in the world without the entity over it.
6. The level of a unit is the lowest level whose cells have a side that is at least the longer side of the box of the unit, on x and z.
7. The cell of a unit is the cell of that level that holds the centre of its box. A centre that lies on the border of two cells is in the cell with the larger coordinate. A coordinate under zero is treated as one over zero: no two cells share a position.
8. Every entity of the world is in exactly one unit, or is always loaded.
9. The report of the build has each unit with its box, its level and its cell, and each entity that is always loaded because it is no unit, with the reason, so that a person can see why something is loaded from far or always.
10. The same input and settings give the same units and cells.

## Verification

Tests named `req_scene_034_*` in `vibe-scene`: units of several sizes, each in the cell and at the level that the criteria give; a parent that does not fit, with children that do; a parent that does not fit over a child that does not fit; centres on a border and under zero; a count of the entities of all units and of the always loaded part against the entities of the scene; two builds compared.

## Notes

What this means for a person who makes a world. A scene that holds a region of some kilometres is larger than any cell. Its instance is always loaded, as one entity, and the houses under it are the units. A house of 20 m is one unit, with its doors and its lamps. A village that is kept under one entity of 400 m is one unit of a higher level, and is loaded as one, from further away.

Two other rules were looked at:

- A cell for each entity alone. A child could be loaded before its parent.
- A unit for each entity without a parent. A world that hangs under one entity would be one unit.

A grid on three axes, for a game in space or in a tall building, is not part of this requirement.

The defaults of the two settings are chosen in the pull request, from a measurement. The study names a cell of 128 m as a common default.

### As built (issue #550)

The units and the cells: criteria 1, 2, 4 to 8 and 10, and criterion 3 without its last part, "no entity under it is marked". That part came with REQ-SCENE-035, so every criterion is built and the status is `Verified`:

- Since issue #639 an entity that has an entity under it that is marked as always loaded is no unit (REQ-SCENE-035, criterion 4).
- Since issue #648 the same holds for an entity under it that names a layer (`req_scene_035_an_entity_over_a_layer_is_always_loaded_alone`). A `Unit` has the layer of its root in `layer`. An entity with the mark of a layer that does not fit the grid is not always loaded, as criterion 4 says for other content: it stops the build (REQ-SCENE-035, criterion 10).

"The report of the build" (criterion 9) came with issue #560: the report of the build of a pack has the result of the function below for each world, in `BuiltWorldReport::parts` (REQ-SCENE-036).

**The function** is `WorldParts::of(scene, sources, registry, models, grid)` of `vibe-scene`. It computes the boxes (REQ-SCENE-033) and gives a `WorldParts`: the units and the entities that are always loaded, both in the order of the scene.

- A `Unit` has its root with its name, the ids of its entities (each before those under it), its box, and its `Cell`: the level and the place on x and z, counted in cells of that level.
- An `AlwaysLoadedEntity` has the entity with its name, its box with everything under it, and the reason, a `WhyAlwaysLoaded`. Until issue #639 its name was `AlwaysLoaded`, which is the mark of REQ-SCENE-035 now.

Since issue #604 the same function then joins the units that a reference goes between (REQ-SCENE-040). A joined `Unit` has the root of the first of its units and the entities of all of them, `WhyAlwaysLoaded` has two more reasons, and `WorldParts::references` has each reference that did it. The entities that a reference made always loaded come after the others in `WorldParts::always_loaded`.

**The grid** is a `GridSettings`: the side of a cell of level 0 and the number of levels. The defaults are 128 and 4, so the cells are 128, 256, 512 and 1024 long. They are not from a measurement, as the notes above ask: nothing loads a cell yet, so there is nothing to measure. 128 is the figure of the study. They are to be looked at again with the first measurement of a world (REQ-SCENE-039). A side that is not more than 0, or a grid without a level, is `SceneError::Grid`.

**A cell** `x`, `z` of a level with the side `s` holds the points from `x * s` up to, and not with, `(x + 1) * s`, and the same on z. So a centre on a border is in the cell with the larger coordinate, and the cells under zero have numbers under zero.

**Out of the grid.** The place of a cell is a whole number of 32 bits. An entity that is further from the origin than such a number of cells reaches, or at a place that is not a number, is always loaded, with a reason of its own. So no two places share a cell. With the default side that is further than 2.7e11 units, where a position in `f32` says little anyway.

**A box without an end**, such as that of a light with a range without end, does not fit and is always loaded.

**Measured** (release build, 100 000 entities under 1 000 parents, 3 runs): dividing the entities adds no time that the measurement can tell from the boxes. For entities with nothing: the boxes alone 94 to 106 ms, the boxes and the parts 102 to 103 ms. The runs differ from each other by more than that for entities with meshes.

Tests: `crates/vibe-scene/tests/world_parts.rs`, and the measurement in `crates/vibe-scene/tests/entity_boxes_time.rs`.
