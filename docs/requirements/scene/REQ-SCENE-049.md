# REQ-SCENE-049: An edit carries the settings of the scene that changed, whole, apart from the entities

| Field | Value |
|---|---|
| ID | REQ-SCENE-049 |
| Area | Scene |
| Priority | High |
| Status | Implemented |
| Source | Issue #922; ADR-0115, step 3; ADR-0120 |
| Crates | `vibe-scene` |

## Requirement

`SceneEdit::between` and `SceneEdit::between_with_instances` SHALL give, in the edit's `settings`, each setting of the scene of `SCENE_SETTINGS` (the ambient light and the fog) whose value differs between the two versions, with its data after the change whole, or `null` when the scene after has none; the value of a setting SHALL be that of the first entity that the spawner spawns of the scene's own entities that has it, and the settings of `SCENE_SETTINGS` SHALL not be in the changes of the entities.

## Rationale

The settings of a scene are data of the whole scene that an entity carries (REQ-RND-032). The spawner leaves them out of the entity (`ComponentRegistry::register_setting`), and the game puts them into resources of its world when it spawns the scene, from the first spawned entity of the scene's own that has each. Step 1 of ADR-0115 compared them as components of their entity, and the game answered with a warning that the change reaches it at the next Play (`EditProblem::Setting`). A merge patch of a setting would have to be put on a resource whose entity the game does not know; the settings are small, and whole they are read by the rules by which a scene is spawned, also when the entity that gives them changes, is removed or is disabled.

## Acceptance criteria

1. A changed field of the fog gives the fog whole in `settings`, and its entity gives no change for it; an entity whose only change was a setting gives no `EntityEdit`.
2. Removing or disabling the entity that carries the settings gives `null` for each; enabling it again gives them whole.
3. The first spawned entity of the document that has a setting gives its value: a change of a later one gives nothing, and removing the setting from the first gives the later one's.
4. A name that is a setting but not one of `SCENE_SETTINGS`, such as one that a game registered, stays a change of its entity.
5. The settings of the entities that an instance puts in are not the scene's.
6. `settings` is written as JSON in the form of ADR-0120, left out when empty, and read back the same; `read_edited_setting` reads a setting by the rules of `read_setting`, a field that the type does not have and data that it cannot read each a `SettingWarning`.

## Verification

Unit tests `req_scene_049_*` in `crates/vibe-scene/src/edits/settings_tests.rs`.
