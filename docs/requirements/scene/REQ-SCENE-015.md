# REQ-SCENE-015: The scene files of the repository use the format that the spawner reads

| Field | Value |
|---|---|
| ID | REQ-SCENE-015 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #46; `assets/scenes/test.vscene`, which was `test_scene.json` |
| Crates | `vibe-scene` |

## Requirement

Every scene file that is kept in the repository SHALL contain only component names and component fields that the engine reads.

## Rationale

The repository has two scene files. `examples/game-from-scene/assets/main.vscene` uses `Mesh.source` and `Material.base_color` and is drawn by a game as written.

`assets/scenes/test_scene.json` was in the shape of the old editor. Eight of its ten entities had `"Material": {"color": [...]}` and none had a `Mesh`. The editor's viewport showed eight coloured cubes and two grey ones. A game showed nothing: the colours were dropped, and without a `Mesh` no entity is drawn. `docs/scenes/scene-format.md` pointed to this file as an example of a scene from the editor.

A file in the repository is copied as a model for new scenes, so it has to be right.

## Acceptance criteria

1. Every file of the repository whose name ends in `.vscene` loads with `SceneDocument::load` and spawns with `SceneSpawner::spawn` without an error.
2. In these files, every component name is one that the engine reads, and every field of a component is a field of its type. Once REQ-SCENE-014 is implemented, this is the same as: spawning gives no warning.
3. After spawning `assets/scenes/test.vscene`, the entity "Red Cube" has a `vibe_renderer::Material` with the base colour `[1.0, 0.2, 0.2, 1.0]` and a `vibe_renderer::Mesh` with the source `Primitive(Cube)`.
4. The test fails when a scene file with an unknown component field is added to the repository.

## Verification

`req_scene_015_the_scene_files_of_the_repository_spawn_as_written` in `crates/vibe-scene/tests/repository_scenes.rs`. It walks the folders of the workspace, without build output and hidden folders, spawns each file whose name ends in `.vscene` into a `World`, and fails when the spawner gives a warning. `req_scene_015_the_red_cube_of_the_test_scene_is_a_red_cube` covers criterion 3.

The scenes of the demo game, under `demo/`, name the physics components of the engine and the components of the game, which the registry of `vibe-scene` does not have. That test leaves the folder `demo` out, and `req_scene_015_the_scenes_of_the_demo_spawn_as_written` in `demo/game/tests/start.rs` spawns each scene of the demo's project with the registry of the demo game, and fails when the spawner gives a warning (issue #599). The scene of `examples/sprite-game` is left out and tested in the same way, by `req_scene_015_the_scene_of_the_game_spawns_as_written` in `examples/sprite-game/tests/play.rs` (issue #628).

## Notes

The file was renamed to `assets/scenes/test.vscene`, so that the test finds it by its ending and the Assets pane lists it as a scene (REQ-EDITOR-060). The eight entities that had a colour got `Material.base_color` and a `Mesh` with a cube. "Ground" and "Parent Entity" have no components, as before, and a game does not draw them.

Alternative considered: delete the file. No code and no other test in the repository reads it. Deleting it also satisfies the requirement. It is kept here because a scene with parents and children is useful for trying the editor by hand.
