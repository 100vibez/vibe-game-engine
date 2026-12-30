# REQ-RND-032: The ambient light and fog of a scene are read with the rules of a component

| Field | Value |
|---|---|
| ID | REQ-RND-032 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Issue #51; `scene_setting` in `crates/vibe-engine/src/game.rs` (removed) |
| Crates | `vibe-engine`, `vibe-renderer`, `vibe-scene` |

## Requirement

When a scene is spawned, the settings `AmbientLight` and `FogSettings` SHALL be read as the spawner reads a component that it knows: a field that is not given SHALL take its default, and data that cannot be read, or a field that the setting does not have, SHALL be reported with the entity and the setting.

## Rationale

Before this was implemented, `spawn_scene_document` read the two settings with `scene_setting`, which called `ComponentData::to_value(...).ok()`. A value that did not read was dropped without a message. Neither `AmbientLight` (`crates/vibe-renderer/src/light.rs`) nor `FogSettings` (`crates/vibe-renderer/src/fog.rs`) had `#[serde(default)]`, so one missing field dropped the whole entry: `"FogSettings": {"enabled": true, "density": 0.05}` gave no fog, and nothing said why.

`docs/scenes/scene-format.md` stated it: "All fields are required. If one is missing, the entry is ignored without a message." The light components (`DirectionalLight`, `PointLight`, `SpotLight`) and `Camera` take defaults for missing fields, and the spawner reports unknown fields and unreadable data of components (REQ-SCENE-014). The settings are skipped by the spawner (`ComponentRegistry::is_setting`), and were therefore checked by neither rule.

## Acceptance criteria

1. A scene whose entity has `"FogSettings": {"enabled": true, "density": 0.05}` gives a `FogSettings` resource with `enabled` true, `density` 0.05 and the default value of every other field.
2. A scene whose entity has `"AmbientLight": {"intensity": 0.5}` gives an `AmbientLight` resource with intensity 0.5 and the default color.
3. A scene whose entity has `"AmbientLight": {"intensity": "bright"}` gives a warning that names the entity, the setting `AmbientLight` and why it could not be read. No `AmbientLight` resource is inserted from it.
4. A scene whose entity has `"FogSettings": {"enabled": true, "colour": [1.0, 0.0, 0.0]}` gives a warning that names the entity, the setting `FogSettings` and the field `colour`, and the resource is inserted with the fields that were given.
5. A setting whose fields are all known and readable gives no warning. The scene files of the repository spawn without one.
6. The warnings of criteria 3 and 4 can be read by a test as values, without capturing the log, as the warnings of REQ-SCENE-014 can.

## Verification

Unit tests named `req_rnd_032_*` in `crates/vibe-engine/src/scene_settings/tests.rs`, next to the code that reads the settings, cover criteria 1 to 4 and 6, and the first part of criterion 5. They spawn a scene with `spawn_scene_document` and read the warnings it returns, which are `SpawnWarning` values of REQ-SCENE-014; the settings are read with `vibe_scene::read_setting`. `req_rnd_032_the_settings_of_the_repository_scenes_read_without_a_warning` in `crates/vibe-engine/tests/repository_scenes.rs` covers the second part of criterion 5.

## Notes

The same rules hold for `SceneBloom` (REQ-RND-097), `SceneGrade` (REQ-RND-098), `SceneFilm` (REQ-RND-101), `SceneBouncedLight` (REQ-RND-105), `SceneSmoothing` (REQ-RND-021, criterion 12) and `AmbientGround` (REQ-RND-168), the other settings of a scene.

Which entity's setting is used when several entities have one is not changed: the first spawned entity that has a readable one. A setting on an entity that is not spawned is not read (REQ-SCENE-004).

When this is implemented, the paragraph of `docs/scenes/scene-format.md` quoted above changes with it.
