# REQ-SCENE-018: An entity of a scene can be an instance of another scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-018 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

An entity of a scene SHALL be able to name another scene, and spawning the scene SHALL put the entities of that other scene under the entity.

## Rationale

A scene cannot refer to another scene. A thing that appears a thousand times is written a thousand times, and a change to it is made a thousand times. A world is one file, so two people cannot work on it at the same time. Decision 5 of ADR-0011 answers both with one mechanism: a scene placed inside a scene.

## Acceptance criteria

1. An entity can have the field `instance`, with the field `scene`: the path of a scene file. Such an entity is called an instance, and the scene that it names is its source.
2. Spawning a scene with an instance spawns the entity itself, with its own name, transform, tags and components, and every entity of the source. An entity of the source that has no parent becomes a child of the instance. The other entities of the source keep their parents.
3. An entity of the source has the components that the source gives it, as if the source was spawned alone.
4. Two instances of the same source in one scene give two sets of entities.
5. The source can have instances itself. They are spawned by the same rules, to any depth.
6. When a source cannot be read, or is not a valid scene (REQ-SCENE-001), the scene is not spawned: the world has no new entity, and the error names the instance and the path.
7. The spawner gets a source through a value that the caller can replace. The default reads the path as a file, relative to the working directory, as the path of a mesh is. A test, or a game that has its scenes as text in the program, gives its own.
8. Reading a document and writing it keeps the instance as it was written: the entities of the source are not copied into the file.
9. A document can be turned into a document that has no instance and that spawns the same world. The build step of ADR-0011 (step 2) uses this.
10. A file with an instance has the format version 2, and the engine writes version 2. A file of version 1 is read with no change to its meaning. REQ-SCENE-016 holds for version 3 and later.
11. The validity rules of REQ-SCENE-001 hold for the scene after its instances are put in: an unknown parent, a cycle of parents and a duplicate id are refused in the same way.

## Verification

Tests named `req_scene_018_*` in `vibe-scene`, with sources given from memory and, for the default, from files in a temporary folder. They compare the entities, parents and components of the world for each criterion. Criterion 9 is tested by spawning both documents and comparing the worlds.

## Notes

A scene that is another scene with changes (a variant) needs nothing more: it is a scene with one instance and the changes of REQ-SCENE-020.

A world split into files that different people edit is a scene whose entities are instances.

The ids of the entities of an instance are REQ-SCENE-019. A scene that contains itself is REQ-SCENE-021.

The path is relative to the working directory because the other paths in a scene are. A path relative to the file that names it is easier to move with its folder, and was not chosen because a scene in memory has no folder. This is a choice that the maintainer can change before the work starts.

This is the first change of the format, and it only adds a field. So bringing a version 1 file up to date is reading it. An older engine refuses a version 2 file (REQ-SCENE-016); without that it would read the scene and leave the instances out without a word.

How the editor shows and edits an instance is not part of this requirement. Criterion 8 makes sure that the editor does not destroy one when it saves.

No limit on the number of instances or on the depth is set here. ADR-0011 asks for limits from measurements of this engine; they come with the build step.

### As built (issue #424)

- The field is `EntityData::instance`, an `InstanceData { scene }`; `EntityData::with_instance` sets it.
- Criterion 9 is `SceneDocument::without_instances(&SceneSources)`. The spawner calls it for a scene that has an instance and spawns the result, so the two cannot differ. `SceneSpawner::check` runs the same steps and the checks of REQ-SCENE-001 without spawning.
- Criterion 7 is the resource `SceneSources` of the world: `SceneSources::new(function)`, and `SceneSources::files()` when the world has none.
- Criterion 6 is `SceneError::Instance`, with the id and name of the instance, the path and the error of the source. For a source deep in other sources, each level wraps the error of the level below. A source is checked alone (REQ-SCENE-001) when it is read.
- Criterion 10: `SCENE_FORMAT_VERSION` is 2. A document that was read has version 2 whatever its file said, so it is written as version 2.
- A source that many instances name is read once in one spawn.
- A disabled instance is not spawned, and neither are the entities of its source (REQ-SCENE-004). Its source is still read and checked, so that criterion 9 gives the whole document.
- The settings `AmbientLight` and `FogSettings` on an entity of a source are not turned into resources by `Game`: it reads them from the entities that are written in the scene itself. No requirement asks for more.
- The editor keeps the field when it loads, copies and saves. It does not show the entities of a source.

Tests: `crates/vibe-scene/tests/instances/placing.rs`.
