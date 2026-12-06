# REQ-SCENE-006: A component type registered by the game is spawned from a scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-006 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #51; `SceneSpawner::spawn_components` in `crates/vibe-scene/src/spawner.rs`; `crates/vibe-scene/src/registry.rs` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

Scene spawning SHALL resolve every component name of a scene entity through a `ComponentRegistry`, and a game SHALL be able to register its own component types in the registry that the initial scene is spawned with.

## Rationale

`ComponentRegistry` is exported by `vibe-scene` and by the prelude of `vibe-engine`. It can register a type under a name and insert it on an entity from JSON (`ComponentRegistry::register`, `ComponentRegistry::spawn`). Nothing outside `registry.rs` uses it.

`SceneSpawner::spawn_components` decides with a fixed `match` on the name: `Camera`, `Material`, `Mesh`, `DirectionalLight`, `PointLight`, `SpotLight` and `Skybox` are inserted, `AmbientLight` and `FogSettings` are skipped for the game loader, and any other name is dropped with a message at debug level. A game therefore cannot put its own component, for example `Health`, in a scene file and get it on the spawned entity. The type that the prelude offers for this does nothing.

`ComponentRegistry::register_builtins` registers `Camera`, `Material` and `Mesh` only, so the registry and the spawner also disagree on the built-in names.

## Acceptance criteria

1. A component type registered under the name `Health`, written on a scene entity, is on the spawned entity with the values of the document.
2. The same holds for the initial scene of a `Game`, with a type the game registered before `Game::run`.
3. Every name the spawner inserts today (`Camera`, `Material`, `Mesh`, `DirectionalLight`, `PointLight`, `SpotLight`, `Skybox`) is registered by the built-in registration and still spawns with no registration by the game.
4. `SceneSpawner` has no list of component names of its own: a registry without a name makes the spawner treat that name as unknown.
5. A name that is not registered produces one warning that names the entity and the component, and the rest of the entity is spawned.
6. Data that a registered type cannot read produces one warning that names the entity and the component, and the rest of the entity is spawned.
7. `SceneSpawner::update_entity` resolves names through the same registry.

## Verification

Tests named `req_scene_006_*`. In `crates/vibe-scene/tests/spawner_registry.rs`, on `SceneSpawner` with a test component `Health`: the values of the document (criterion 1), the seven built-in names with no registration, and the list of the names that the built-in registration has (criterion 3), an empty registry, with which `Mesh` and `Material` are unknown (criterion 4), one warning for a name that is not registered and one for data that the type cannot read, with the rest of the entity spawned (criteria 5 and 6), and `SceneSpawner::update_entity` (criterion 7). The warnings are read as values from the spawner, not from the log. In `crates/vibe-engine/tests/scene_components.rs`: the initial scene of a `Game` with a type registered by `Game::register_component`, before and after the scene is named (criterion 2). Criterion 4 is also checked by inspection: `crates/vibe-scene/src/spawner.rs` names no component type.

## Notes

Design choice: the registry drives the spawner. The alternative is to delete `ComponentRegistry` from `vibe-scene` and from the prelude and keep the fixed `match`; then a game has no way to spawn its own components from a scene, and REQ-SCENE-003 has to be met with a second fixed list.

REQ-SCENE-003 asks for the same mechanism for the physics components (its criteria 3 and 4). This requirement states the mechanism for every component and for the types of a game; REQ-SCENE-003 keeps the physics schema. Criterion 5 here repeats criterion 3 of REQ-SCENE-003 on purpose, so that each can be verified alone.

`AmbientLight` and `FogSettings` are resources, read by `spawn_scene_document` in `crates/vibe-engine/src/game.rs`. How they are read belongs to the renderer requirements (issue #86). Here they only must not be reported as unknown names.

How a game reaches the registry (a method of `Game`, a resource, a plugin) is left to the implementation.

A game reaches the registry through `Game::register_component`. The registry is a resource of the world, `ComponentRegistry`; `SceneSpawner::spawn`, `spawn_reporting` and `update_entity` use it, and the built-in registry when the world has none. `SceneSpawner::spawn_with` takes a registry as an argument.

`AmbientLight` and `FogSettings` are registered as settings of the scene (`ComponentRegistry::register_setting`), so they are not reported as unknown names.

`SpawnWarning` has a `problem` of the type `SpawnProblem`: an unknown field (REQ-SCENE-014), an unknown component, or data that cannot be read.
