# REQ-SCENE-040: Entities of a world that refer to each other are loaded together

| Field | Value |
|---|---|
| ID | REQ-SCENE-040 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

The build step SHALL put two entities of a world into one unit when a component of the one refers to the other, so that no entity in the running world refers to an entity that is not loaded.

## Rationale

A component can refer to another entity of its scene (REQ-SCENE-022): a door names its switch. After the spawn the field holds the entity. In a world that is loaded in parts, the switch can be in a cell that is not loaded. Today an id that no entity has is a warning, and the component is left out (REQ-SCENE-022, criterion 4). So a door would lose its component whenever its switch is far away.

## Acceptance criteria

1. When a component of an entity of one unit refers to an entity of another unit, the two units become one. Its box holds both, and its level and its cell follow from that box (REQ-SCENE-034).
2. This is done until no reference goes from one unit to another.
3. A unit that was joined and no longer fits the grid is always loaded, whole.
4. A reference to an entity that is always loaded joins nothing.
5. When an entity that is always loaded refers to an entity of a unit, the unit becomes always loaded.
6. A reference between an entity of a layer and an entity that is not of that layer is an error of the build, which names both entities and the component. It is no error when the entity that is referred to is always loaded.
7. The report of the build has each reference that joined units or made a unit always loaded: the two entities and the component. So a person sees which reference made something large.
8. With any set of cells loaded, each reference of an entity in the running world holds an entity that is in the running world, and the spawn gives no warning for it.
9. An id that no entity of the world has is the warning of REQ-SCENE-022, as before.

## Verification

Tests named `req_scene_040_*` in `vibe-scene` and, for criterion 8, in `vibe-engine`: two units far apart with a reference; a chain of three; a join that no longer fits the grid; references to and from an entity that is always loaded; a reference into a layer; the report; each cell of a small world loaded alone, with the references of its entities checked.

## Notes

One reference to an entity that is far away makes a large unit, which is loaded from far or always. The report of criterion 7 is there to find it.

Two other rules were looked at:

- A reference is empty while the entity that it names is not loaded. Then the type of the field has to be able to be empty, and the engine has to fill it each time a cell is loaded and to empty it each time one is removed. It can replace this rule later, when joined units prove to be too large.
- A reference forces the other cell to load. Then the header needs what each cell depends on, and one cell can pull in a chain of cells.

Criterion 6 is strict because content of a layer can be off while the entity that refers to it is loaded. It can be made less strict later, for a reference from a layer to content of no layer in the same cell.
