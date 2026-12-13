# REQ-EDITOR-073: Add Component offers the components that the game of the project describes

| Field | Value |
|---|---|
| ID | REQ-EDITOR-073 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #573; ADR-0028 |
| Crates | `vibe-editor`, `vibe-scene`, `vibe-engine` |

## Requirement

The editor SHALL offer in Add Component each component type that the game of the open project describes in the file `Components.vtypes` of the project, and add it with the data of a new component of that type, as one step that can be undone.

## Rationale

A game registers its own components (`Game::register_component`), and the levels of the demo game are built from them (`devlog/roadmap/demo-game.md`, line G7). The Inspector offered nine built-in components, from a list in the editor, so a component of a game could be put into a scene only by writing its file by hand. ADR-0028 decides that the game describes its types and writes them into its project, and that the editor reads them and runs no code of the game.

## Acceptance criteria

1. `Game::write_component_types` writes the described types of the game into a file: JSON with `version` 1 and, for each type that is registered and described, its name, the data of a new component and the kinds of the fields that the type gives. A type that is registered and not described is not in it; the built-in types of the engine are. `Game::run` writes the file named by the environment variable `VIBE_WRITE_COMPONENT_TYPES` and returns without a window.
2. When a project with that file is opened, Add Component lists the described types of the game that the entity does not have, after the built-in components.
3. A click on one adds the component with the data of a new one, as one undo step. A game that spawns the scene reads the component with the values of `Default`, and reports no problem. A type that the entity has is not offered again, and is offered again after Undo.
4. Without the file, the editor offers the components of the engine only: the built-in components, and the described types of the engine that have no place of their own in the menu (for example `CharacterController`, `AudioSource` and the physics components of REQ-SCENE-043). It reports nothing. A file that cannot be read, or that has another version, is a warning in the Console that names the file.
5. The file is read again each time the project is opened.
6. A type of the file with the name of a type of the engine does not replace the type of the engine.

## Verification

Tests in `crates/vibe-editor/tests/game_components/offered.rs`, named `req_editor_073_*`, with `egui_kittest` and a game made in the test (`crates/vibe-editor/tests/game_components/main.rs`): its type `Door` is registered and described, and `Secret` is registered only. Criterion 3 spawns the scene with `SceneSpawner::spawn_reporting`. The environment variable of criterion 1 is checked by `req_editor_073_run_writes_the_types_when_it_is_asked_to` in `crates/vibe-engine/src/game/component_types.rs`.

## Notes

The editor knows the types of the engine from `vibe_engine::component_registry`, which describes them too. The built-in components keep their place in the menu (REQ-EDITOR-067). Nothing writes the file again by itself yet: a user runs the game with the variable and opens the project again. Play mode that runs the game (G8 of the demo plan) will do it, as ADR-0028 says.
