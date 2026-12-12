# REQ-SCENE-034: The build step puts the content of a world into cells of a grid with levels

| Field | Value |
|---|---|
| ID | REQ-SCENE-034 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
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
