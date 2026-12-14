# REQ-SCENE-040: Entities of a world that refer to each other are loaded together

| Field | Value |
|---|---|
| ID | REQ-SCENE-040 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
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

### As built (issue #604)

The build step joins the units that a reference goes between, and a joined unit is one unit for a game: criteria 1 to 5 and 7 to 9. Criterion 6 was open then: there were no layers before REQ-SCENE-035. Issue #648 built it; see "As built (issue #648)" below.

**What a reference is.** A text in the data of a component is a reference when it is the id of another entity that is spawned from the scene, with the entities of every instance put in. An `EntityRef` is written so (REQ-SCENE-022). The data does not say which fields are of that type, so every text is looked at, as the spawner does for the ids of an instance. A text field of another type that holds the id of an entity joins units too. An entity of an instance is named by the id that it has in the world. An id that no entity has, or that an entity has that is not enabled, joins nothing: the build step gives the warning of REQ-SCENE-022 and leaves the component out, as before (criterion 9).

**The joining** is a part of `WorldParts::of` of `vibe-scene`, after the units of REQ-SCENE-034 are made.

- A reference from an entity of one unit to an entity of another makes the two one unit, whichever of the two is written first. This goes on until no reference goes from one unit to another. The joined `Unit` has the root and the name of the first of its units in the order of the scene, the entities of all of them, and a box around all of them. Its level and its cell follow from that box.
- A joined unit that is longer than a cell of the highest level is always loaded, whole: each of its entities is in `WorldParts::always_loaded`, with the reason `WhyAlwaysLoaded::JoinedTooLarge`.
- A reference from a unit to an entity that is always loaded joins nothing.
- A reference from an entity that is always loaded to an entity of a unit makes that unit always loaded, with every unit that is joined to it, whatever its size. The reason is `WhyAlwaysLoaded::NamedByAlwaysLoaded`.

**The report** is `WorldParts::references`, which the report of the build of a pack has in `BuiltWorldReport::parts`. A `UnitReference` has the id and the name of the entity with the component, the name of the component, the id and the name of the entity that is named, and a `ReferenceEffect`: `JoinedUnits` or `MadeAlwaysLoaded`. It has every reference that goes from one unit of REQ-SCENE-034 to another, or from an entity that is always loaded to a unit. So when two references join the same two units, both are in it, and a person who takes one away sees the other. A reference inside one unit and a reference to an entity that is always loaded are not in it. An entity that a component names twice is in it once for that component.

**In the pack.** A part of a world says which of its entities are put into a running world together: `RuntimeScene::together` has the two entities of each reference that joined units. The two are in one part, a cell or the always loaded part. Since issue #662 the always loaded part has every pair of its entities of which one names the other (REQ-SCENE-039). `RuntimeScene::into_units` gives their units as one unit, with its entities in the order of the part. So a joined unit appears whole, in one frame (REQ-SCENE-039, criterion 6), and no component of a cell waits for a later unit. **The form of a runtime scene changed for it: `RUNTIME_SCENE_VERSION` is 4** (it is 5 since REQ-SCENE-044). Bytes of version 3 are refused, and a pack is built again.

**In a game** nothing of `Worlds` changed. The thread that reads a part divides it with `into_units`, as before.

**Limits.**

- An entity that is always loaded for its size is a unit of its own in the always loaded part. When it named an entity of a later unit of that part, its component was read when the last unit of the part was there. Since issue #662 the two are put into the running world together (REQ-SCENE-039, "As built (issue #662)").
- One reference to an entity that is far away makes a large unit or an always loaded one. Nothing limits this. The report is there to find it.
- The build step knows the references that the scene has. A reference that code makes in a running game (`EntityRef::new`) is the business of the game.
- A world without a pack, read from its text scene, is spawned whole (REQ-SCENE-037, criterion 14), so every reference finds its entity.

**Measured** (release build, the 100 000 entities of `crates/vibe-scene/tests/entity_boxes_time.rs`, which have no reference, 3 runs on the machine of the session): the boxes alone took 90 to 101 ms, and the boxes with the parts 95 to 113 ms. Before this issue REQ-SCENE-034 states 94 to 106 ms and 102 to 103 ms. So looking for references adds no time that this measurement can tell from the rest. A world with many references was not measured.

Tests: `crates/vibe-scene/tests/world_references/` for the joining, the report and the units of a part, and `crates/vibe-engine/tests/world_references.rs` for a game: each cell of a world loaded alone, a joined unit with a budget of zero, and a load point that crosses the world.

### As built (issue #648)

Criterion 6, with the layers of REQ-SCENE-035. With it every criterion is built, so the status is `Verified`.

A reference stops the build with `SceneError::ReferenceOutOfLayer` when the entity that is named is of a unit, and the entity with the component is not of the same layer as that unit:

| The entity with the component | The entity that is named | What the build does |
|---|---|---|
| Of a unit of no layer | Of a unit of a layer | Error |
| Of a unit of a layer | Of a unit of no layer | Error |
| Of a unit of a layer | Of a unit of another layer | Error |
| Always loaded | Of a unit of a layer | Error |
| Of a unit of a layer | Always loaded | Nothing: the reference joins nothing (criterion 4) |
| Of a unit of a layer | Of another unit of the same layer | The two units become one unit of that layer (criterion 1) |

The error has a `LayerReference`: the id and the name of both entities, the name of the component, and the layer of each of the two, which is `None` for an entity of no layer. The place of the two entities plays no part: two entities in the same cell are refused too, as the criterion says.

An entity that is always loaded is of no layer (REQ-SCENE-035, criterion 10), so its reference to an entity of a layer is refused. Without the layer it would make the unit always loaded (criterion 5).

**A joined unit of a layer** is in the part of its layer in its cell, and that part says which of its entities are put into a world together (`RuntimeScene::together`). A joined unit of a layer that no longer fits the grid is not made always loaded, as criterion 3 says for content of no layer: the build stops with `SceneError::LayerWithoutPlace` and the reason `JoinedTooLarge` (REQ-SCENE-035, criterion 10).

**In a running game** (criterion 8). Since issue #652 a game turns a layer on (REQ-SCENE-038). `req_scene_040_the_content_of_a_layer_that_is_on_has_the_entities_that_it_names` in `crates/vibe-engine/tests/world_layers_text.rs` loads a layer whose entities name an entity of the same layer in another cell and an entity that is always loaded: each reference holds an entity that is in the running world.

Tests: `crates/vibe-scene/tests/world_references/layers.rs`, and `req_scene_040_a_reference_into_a_layer_stops_the_build_of_the_pack` in `crates/vibe-engine/tests/world_layers.rs`.
