# REQ-SCENE-014: A field that a component does not have is reported when a scene is spawned

| Field | Value |
|---|---|
| ID | REQ-SCENE-014 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #46; `SceneSpawner::spawn_components` in `crates/vibe-scene/src/spawner.rs` |
| Crates | `vibe-scene` |

## Requirement

When the data of a component that the spawner knows has a field that the component type does not have, the spawner SHALL report the entity, the component and the field as a warning, and SHALL still spawn the component from the fields it knows.

## Rationale

`spawn_components` reads each known component with `ComponentData::to_value`. `Material`, `Mesh` and the light components have `#[serde(default)]` and do not reject unknown fields. A wrong field name is therefore dropped without a message, and the field that was meant takes its default.

Both defects of issue #46 stayed hidden this way. `"Material": {"color": [...]}` gives a white material, and `"Mesh": {"path": "..."}` gives a cube. `docs/architecture/scene-format.md` states the rule: "Fields that the reader does not know are ignored without a message."

With a report, a scene in an old shape, or a scene with a typing error, says what is wrong when it is loaded.

## Acceptance criteria

1. Spawning an entity "Crate" with `"Material": {"color": [1.0, 0.0, 0.0, 1.0]}` gives a warning that names the entity "Crate", the component `Material` and the field `color`.
2. Spawning an entity with `"Mesh": {"path": "a.glb"}` gives a warning that names the component `Mesh` and the field `path`.
3. In both cases the entity is spawned with the component, and the fields that were not given have their defaults.
4. A component whose fields are all known gives no warning. `examples/game-from-scene/assets/main.scene.json` spawns without one.
5. A test can read the warnings as values from the spawner, without capturing the log.
6. The data of a component that the spawner does not know is not checked for fields. The name itself is reported, by REQ-SCENE-006.

## Verification

Unit tests named `req_scene_014_*` in `crates/vibe-scene/src/spawner.rs` cover criteria 1 to 3, 5 and 6, and the first part of criterion 4. They read the warnings from `SceneSpawner::spawn_reporting`. `req_scene_014_the_example_scene_spawns_without_a_warning` in `crates/vibe-scene/tests/repository_scenes.rs` covers the second part of criterion 4. Unit tests of the same prefix in `crates/vibe-scene/src/fields.rs` check how the field names of a component type are found.

## Notes

`SceneSpawner::spawn` writes each warning to the log. `SceneSpawner::spawn_reporting` returns them as `SpawnWarning` values and writes nothing.

The field names of a component type are not listed by hand: they are the names that the type's derived `Deserialize` asks for. A component type that is not a struct with named fields is not checked.

REQ-SCENE-003, criterion 3, asks for a warning for a component name that the spawner does not know. This requirement is about the fields of a component it does know.

Alternatives considered:

- Reject the component, as for data of the wrong type. A scene from an older version of the format would then lose the component, where today it keeps the other fields.
- Reject the whole scene. Too strict while the format has no version number.
- Accept the old names (`color`, `path`) as second names. See the Notes of REQ-SCENE-010 and REQ-EDITOR-061.

`AmbientLight` and `FogSettings` are read by `Game`, not by the spawner, and are not covered here.
