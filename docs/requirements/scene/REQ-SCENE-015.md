# REQ-SCENE-015: The scene files of the repository use the format that the spawner reads

| Field | Value |
|---|---|
| ID | REQ-SCENE-015 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #46; `assets/scenes/test_scene.json` |
| Crates | `vibe-scene` |

## Requirement

Every scene file that is kept in the repository SHALL contain only component names and component fields that the engine reads.

## Rationale

The repository has two scene files. `examples/game-from-scene/assets/main.scene.json` uses `Mesh.source` and `Material.base_color` and is drawn by a game as written.

`assets/scenes/test_scene.json` is in the shape of the old editor. Eight of its ten entities have `"Material": {"color": [...]}` and none has a `Mesh`. The editor's viewport shows eight coloured cubes and two grey ones. A game shows nothing: the colours are dropped, and without a `Mesh` no entity is drawn. `docs/architecture/scene-format.md` points to this file as an example of a scene from the editor.

A file in the repository is copied as a model for new scenes, so it has to be right.

## Acceptance criteria

1. Every file that `git ls-files` lists and whose name ends in `.scene.json`, and `assets/scenes/test_scene.json` if it is kept under that name, loads with `SceneDocument::load` and spawns with `SceneSpawner::spawn` without an error.
2. In these files, every component name is one that the engine reads, and every field of a component is a field of its type. Once REQ-SCENE-014 is implemented, this is the same as: spawning gives no warning.
3. After spawning `assets/scenes/test_scene.json`, the entity "Red Cube" has a `vibe_renderer::Material` with the base colour `[1.0, 0.2, 0.2, 1.0]` and a `vibe_renderer::Mesh` with the source `Primitive(Cube)`.
4. The test fails when a scene file with an unknown component field is added to the repository.

## Verification

To be written: `req_scene_015_the_scene_files_of_the_repository_spawn_as_written` in a new file `crates/vibe-scene/tests/repository_scenes.rs`. It finds the scene files from the root of the workspace and spawns each into a `World`.

## Notes

Criterion 3 needs a decision on which entities of `test_scene.json` get a `Mesh`. The entities with a colour are the natural ones; "Ground" and "Parent Entity" have no components today.

Alternative considered: delete `assets/scenes/test_scene.json`. No code and no test in the repository reads it; only `scene-format.md` names it. Deleting it also satisfies the requirement. It is kept here because a scene with parents and children is useful for trying the editor by hand.

If REQ-EDITOR-060 is accepted, the file should be renamed to `test_scene.scene.json` or similar, so that the Assets pane lists it as a scene.
