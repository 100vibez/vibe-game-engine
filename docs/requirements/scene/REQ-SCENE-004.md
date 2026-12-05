# REQ-SCENE-004: A disabled entity takes no part in a running game

| Field | Value |
|---|---|
| ID | REQ-SCENE-004 |
| Area | Scene |
| Priority | High |
| Status | Verified |
| Source | Issue #51; `SceneSpawner::spawn_entity_data` in `crates/vibe-scene/src/spawner.rs` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

Scene spawning SHALL NOT spawn an entity whose `enabled` field is `false`, nor any descendant of such an entity.

## Rationale

`EntityData` has an `enabled` field that defaults to `true` (`crates/vibe-scene/src/entity.rs`). `SceneSpawner::spawn` and `SceneSpawner::spawn_entity_data` never read it, so a game spawns and draws an entity that the scene marks as disabled. The editor reads the field: `EntityRenderer::prepare` in `crates/vibe-editor/src/entity_renderer.rs` skips a disabled entity, `entity_at` in `crates/vibe-editor/src/shell/viewport/pick.rs` does not pick it, and the Inspector has a checkbox for it. The editor and the game therefore show different things for the same file.

`spawn_scene_document` in `crates/vibe-engine/src/game.rs` reads `AmbientLight` and `FogSettings` from every entity of the document, also without reading `enabled`.

## Acceptance criteria

1. Spawning a scene with one enabled and one disabled entity adds one entity to the world, and the returned `EntityIdMap` has no entry for the disabled one.
2. An enabled entity whose parent is disabled is not spawned. The same holds for every deeper descendant.
3. An entity whose `enabled` field is missing from the JSON is spawned.
4. A disabled parent is not an error: the spawn returns `Ok`, and no spawned entity has a `Parent` or a `Children` entry that refers to an entity that was not spawned.
5. `AmbientLight` or `FogSettings` data on an entity that is not spawned is not inserted as a resource.

## Verification

Tests named `req_scene_004_*` in `crates/vibe-scene/tests/spawner.rs` cover criteria 1 to 4: they count the entities of the world and read the `EntityIdMap`, also for a child that the document lists before its disabled parent, and they follow every `Parent` and `Children` entry of the world back to the map. Criterion 5 is covered by `req_scene_004_settings_of_a_disabled_entity_are_not_inserted` and its counterpart for a spawned entity, in the test module of `crates/vibe-engine/src/game.rs`.

## Notes

Design choice: a disabled entity is not spawned. The alternative is to spawn it with a marker component and make every engine system (render extraction, lights, cameras, physics) skip it, so that a game can enable it while running. That is a larger feature and touches every system that queries entities; it can be a later requirement that supersedes this one. With the choice made here, a game that wants to switch an entity on later has to spawn it itself.

The editor hides only the disabled entity itself, not its children. Criterion 2 makes the game stricter than the editor; the editor's behaviour is not changed by this requirement.

The validation of REQ-SCENE-001 applies to the whole document, including disabled entities.
