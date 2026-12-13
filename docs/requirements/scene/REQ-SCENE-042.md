# REQ-SCENE-042: A game that depends on the engine alone derives the serialization of its components

| Field | Value |
|---|---|
| ID | REQ-SCENE-042 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #599, the components of the demo game; `vibe_engine::advanced::serde` in `crates/vibe-engine/src/lib.rs` |
| Crates | `vibe-engine` |

## Requirement

`vibe-engine` SHALL give a game the serialization library under one path, so that a crate whose only dependency is `vibe-engine` can derive `Serialize` and `Deserialize` for its components and register them with `Game::register_component`.

## Rationale

`Game::register_component::<T>` asks for `T: Serialize + DeserializeOwned` (REQ-SCENE-006). `vibe-engine` gave the module `advanced::serde`, "serialization traits for custom components", with the two traits and their derive macros in it, and nothing else. The code that the derive macros write names the library itself (`_serde::Serializer`, `_serde::__private`), and finds it only when the crate that derives depends on `serde`, or when the attribute `#[serde(crate = "...")]` names a path to the whole library. Neither was possible with `vibe-engine` alone: the demo crate `vibe-demo`, whose only dependencies are `vibe-engine` and the logger, could not derive the traits for its `Player` or `Door`.

A new dependency of a game crate is a change of `Cargo.lock`, a shared file of the repository (`CLAUDE.md`), and every game would have to keep its version of `serde` in step with the engine's. Bevy re-exports `serde` from `bevy::reflect` for the same reason.

## Acceptance criteria

1. `vibe_engine::advanced::serde` is the serialization library, so `#[serde(crate = "vibe_engine::advanced::serde")]` on a type of a game makes its derived `Serialize` and `Deserialize` compile without a dependency on `serde`.
2. `vibe_engine::advanced::serde::Serialize` and `vibe_engine::advanced::serde::Deserialize` still name the traits and their derive macros.
3. A component derived this way is spawned from a scene with the values of the scene, once the game registered it.

## Verification

- Criterion 1, by inspection and by the build: `demo/game/Cargo.toml` has no `serde`, and the components in `demo/game/src/components.rs` derive both traits with the attribute. The documentation test of `vibe_engine::advanced::serde` derives a component with it and registers it.
- Criterion 2: the same documentation test imports the traits by those paths.
- Criterion 3: `req_scene_042_the_components_of_the_demo_are_read_from_its_scene` in `demo/game/tests/start.rs` starts the demo without a window and reads `Player`, `Pickup`, `PressurePlate` (with the gate that it names), `Door` and `LevelExit` with the values of the courtyard. The tests in `demo/game/tests/pieces.rs` and `demo/game/tests/playthrough.rs` play with them.

## Notes

The alternative was to add `serde` to the manifest of each game. It is what a crate outside this repository can do; inside it, it changes `Cargo.lock` with each game, and a game could get a second version of the library whose traits are not the ones the engine asks for.
