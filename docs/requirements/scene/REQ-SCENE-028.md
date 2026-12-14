# REQ-SCENE-028: A runtime scene gives the same world as its text scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-028 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

Loading a runtime scene SHALL give the same world as spawning the text scene that it was built from.

## Rationale

Two ways to load a scene exist after this step. A game is made with text scenes and shipped with runtime scenes. If the two differ, a defect shows only in the shipped game. ADR-0011 asks for a test that loads the same scene both ways and compares the worlds.

## Acceptance criteria

1. A function spawns a runtime scene into a world and returns a handle. REQ-SCENE-023 holds for it: the entities carry the handle, are found by id, and are removed by it.
2. For the same scene, both ways give the same entities: the same ids, names, tags, transforms bit for bit, parents, and order of children.
3. For the same scene, each entity has the same components both ways. Two components are the same when they are written as the same text.
4. The settings of a scene are read the same both ways.
5. A runtime scene is spawned as an instance from code (REQ-SCENE-024), any number of times, with the same ids as the text scene gives.
6. A component that the build step gave a warning for is missing both ways.
7. The comparison runs on every scene file of the repository and on test scenes with instances inside instances, changes, references, a hierarchy, tags and entities that are not enabled.

## Verification

Tests named `req_scene_028_*`: one function compares two worlds by criteria 2 to 4 and is used for every scene of criterion 7. A test changes one value in a built scene and sees the comparison fail, so that the comparison itself is tested.

## Notes

Components of a type that cannot be written as text are compared by a function that the test gives.

The time to load a scene both ways is measured once, with a stated scene, and the numbers are written in the pull request. This requirement sets no limit: the limits are set from measurements of this engine.

### As built (issue #479)

All seven criteria are built, in two pull requests: criteria 1, 2, 3, 4, 6 and 7 in the first, and criterion 5 in the second (its own heading below). So the status is `Verified`.

Criterion 4 is the reading of a setting. What a game does with a setting that it has read, which is a resource of the world, is not in this requirement: the engine does it for a text scene, and for a runtime scene when a game loads one from a pack (REQ-SCENE-031, built with issue #526).

**The functions** are on `SceneSpawner`, beside those of a text scene: `spawn_runtime` (warnings to the log), `spawn_runtime_reporting` (warnings as values, with the registry of the world) and `spawn_runtime_with` (with a given registry). They return the handle of REQ-SCENE-023.

**One code for both ways.** The steps of a spawn were in `SceneSpawner::spawn_with`. They are now one function, `spawn_entities`, that both ways call: every entity without its components, then the components, then the parents in the order of the scene. The check of a scene (an id that is used twice, a parent that is not there, an entity that is its own ancestor) is one function for both forms too. So a difference between the two worlds can come only from the components, which the registry reads from text on one way and from bytes on the other.

**A runtime scene is checked before it is spawned**, as a text scene is. The build step makes no scene that fails the check, but the bytes can come from anywhere. A scene that fails spawns nothing.

**Warnings at load.** The build step has reported what the text scene has and a type cannot use, and such a component is not in the runtime scene (criterion 6). The spawn reports a name that its registry does not have and data that its type cannot read, which happens when the registry is not that of the build (REQ-SCENE-029 will refuse such a scene whole). It also reports a field that a type does not have, for a component that is carried as text.

**Settings (criterion 4).** `RuntimeEntity::read_setting` reads a setting as `read_setting` reads it from the entity of the text scene; both call one function. The loader of a text scene reads the settings of the entities that the scene has itself, and not those of an entity of an instance. A runtime scene has all entities in one list, so each entity now says where it comes from (next point), and a loader reads the settings of those with no `source_ids`.

**The form changed: `RUNTIME_SCENE_VERSION` was 2 with this part** (it is 3 since criterion 5). A `RuntimeEntity` has `source_ids`: for an entity of an instance, the ids on the way to it, each as its own file has it, starting with the id of the instance in the text scene. They are empty for an entity that the text scene has itself. `derived_id(source_ids[0], &source_ids[1..])` is the id of the entity, and `derived_id(instance, &source_ids)` is the id that the text way gives it inside an instance from code, which is what criterion 5 needs. Bytes of version 1 are refused.

**The comparison** is `assert_same` in `crates/vibe-engine/tests/both_ways/mod.rs`. It spawns the text scene, builds the runtime scene, writes it as bytes, reads the bytes and spawns them into a second world, which has no sources of scenes. It compares, entity by entity in the order of the scene: the id, the name, the tags, the bits of the transform, the parent and the children (each by the entities of the world and by the ids), and every component written as text. It fails when the scene uses a registered component that it has no writer for. It also compares the warnings of the text spawn with those of the build, and the settings as each way reads them.

**What is compared (criterion 7):** every scene file of the repository, and a test scene with an instance inside an instance, changes that go two scenes deep, references before and after the entity that is named, a child written before its parent, tags, entities that are not enabled (in the scene, in a source, and by a change), components of the engine, a type that is carried as text, and a type with a function of its own. A test changes a name, a tag, one bit of a transform, the order of two children, a parent, and a component (gone, and with another value), and sees the comparison fail each time.

**The time to load** is measured by a test that runs on request (`req_scene_028_time_to_load_a_scene_both_ways`, marked `ignore`). The numbers are in the pull request.

Tests: `req_scene_028_*` in `crates/vibe-engine/tests/runtime_spawn.rs`. The scenes are in `crates/vibe-engine/tests/runtime_scenes/mod.rs`.

### As built: an instance from code (issue #479, criterion 5)

**The functions** are `SceneSpawner::spawn_runtime_instance(world, scene, instance, transform)` and `spawn_new_runtime_instance(world, scene, transform)`, which makes a new instance id each time. They are the two functions of REQ-SCENE-024 for a runtime scene, and return the same handle. Warnings go to the log, as with those two.

**The ids** are those of the text way. An entity that the text scene has itself gets `derived_id(instance, &[id])`, and an entity of an instance gets `derived_id(instance, &source_ids)`. An entity without a parent is placed by the transform, with the function that the text way uses, so the numbers are the same bit for bit.

**The names of entities in components.** The text way renames a scene before it spawns it as an instance: a text in the data of a component that is the id of an entity of the same file becomes the id of that entity in the instance. It does this for every such text, not only for a field that is an `EntityRef`, and only for an id of the file that the text is written in. A runtime scene has to give the same component, and it has two forms of data:

- **Bytes.** A field that is an `EntityRef` is read from the bytes with the id of the scene as it is; while an instance is spawned it gets the id of the same entity in the instance, and holds that entity. Other fields in bytes cannot be renamed.
- **Text.** The runtime scene says which texts name an entity: `RuntimeEntity::ids_in_text` has, for each, the name of the component, the place of the text among the texts of the data, and the ids on the way to the entity that is named. The spawn of an instance writes `derived_id(instance, &way)` there. The entity that is named does not have to be spawned: a text can name one that is not enabled, and the text way renames that too.

**The build step decides, by doing it.** It makes the text scene an instance once, with a fixed instance id, as the spawner does, and compares each component with that:

- The texts that differ between the scene as it is and the instance are the texts that name an entity. They become `ids_in_text`, for a component that is carried as text.
- For a component in bytes whose data has the id of an entity of the scene, it reads the bytes as an instance from code reads them, and the data of the instance as the text way reads it. When the two do not give the same component, the component is carried as text, and `BuiltScene::kept_as_text` says "in an instance from code, the bytes give another component than the text". This happens for a field that holds the id of an entity and is not an `EntityRef`, and for a reference against the rule of REQ-SCENE-022 (below).

So a component with references only stays in bytes, and every other case is text with the places written down. The spawn itself guesses nothing.

**A reference against the rule.** REQ-SCENE-022 says that a reference names an entity of the same file. A reference in a source that names an entity of the scene around it, or one that names an entity inside an instance by the id that it has in the world, finds its entity when the scene is spawned as it is, both ways. In an instance from code the text way does not rename it, so it names no entity of the instance: the component is left out with a warning. The runtime way does the same, because such a component is carried as text with no place written down. A test has both cases.

**The form changed: `RUNTIME_SCENE_VERSION` is 3**, for `ids_in_text` (it is 4 since REQ-SCENE-040 and 5 since REQ-SCENE-044). Bytes of version 2 are refused.

**What the build costs.** The build step now puts the instances of a scene in two times (the second time for the instance that it tries), so each source is read two times, and it reads each component that names an entity two more times. The time of the build of the scene of the measurement is in the pull request. The time to load a scene as it is does not change: `ids_in_text` is read only for an instance.

**What is compared (criterion 7 for instances):** every scene file of the repository, the test scene of the first part, and a scene with a note that names an entity in fields that are not references, a type with a function of its own that reads an id, a reference that a change of the scene around sets, a text that names an entity that is not enabled, and the two references against the rule. A test takes `ids_in_text` out of one entity and sees the comparison fail.

Tests: `req_scene_028_*` in `crates/vibe-engine/tests/runtime_instances/mod.rs`, which is a part of the test program `runtime_spawn`.
