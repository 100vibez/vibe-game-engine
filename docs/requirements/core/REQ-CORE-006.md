# REQ-CORE-006: The ECS library is named in one module of the core

| Field | Value |
|---|---|
| ID | REQ-CORE-006 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issue #248; decision 8 of `docs/decisions/ADR-0012-ecs-border.md`, and the first part (2a) of its order |
| Crates | `vibe-core`, and every crate that uses the ECS |

## Requirement

One module of `vibe-core` SHALL be the only code of the workspace that names the ECS library, and a crate or a game SHALL be able to declare components, resources and events, and to write systems, without naming it.

## Rationale

Seven crates listed the library `bevy_ecs` and imported from it, the prelude of the engine exported its types by its paths, and a game with a component of its own had to list the library in its own `Cargo.toml`, with the version of the engine. The library has a breaking release every few months. ADR-0012 makes it a private part of the core; this is the first part of that border.

## Acceptance criteria

1. `vibe_core::ecs`, also reachable as `vibe_engine::ecs`, has every ECS name that the workspace uses.
2. No source file and no manifest under `crates/` and `examples/` names the library, except the module `crates/vibe-core/src/ecs/` and `crates/vibe-core/Cargo.toml`, and except the exception of the Notes.
3. A check that CI runs fails when a new line outside those files names the library.
4. A type is made a component with `component!`, a resource with `resource!` and an event with `event!`. The type can have type parameters.
5. A game that depends only on `vibe-engine` declares a component and a resource, adds a system that reads and writes them, and runs. Its manifest does not list the library.
6. `vibe_engine::advanced::ecs` does not exist.
7. No behaviour of the engine changes: every test that passed before passes.

## Verification

Tests named `req_core_006_*` in `crates/vibe-engine/tests/ecs_border.rs` cover criteria 4 and 5: a component, a resource, an event and a type with a parameter that are declared with the macros, and a system over them, with no import but `vibe_engine::prelude` and `vibe_engine::ecs`. `examples/physics-demo`, which CI builds, is the game of criterion 5 with a manifest: it has its own component and resources and does not list the library.

Criteria 2 and 3 are the rule `ecs_library` of `scripts/code_standards.py`, which the CI job for code limits runs. Criterion 6 is checked by inspection, and criterion 7 by the test suite.

## Notes

**Exception: `vibe-input`.** `vibe-core` depends on `vibe-input`, because the window loop of `App` writes the keyboard, mouse and touch resources. So `vibe-input` cannot take its names from `vibe-core`, and it still lists the library, in its manifest and in four files. The baseline of the check records these five lines, and they can only become fewer. The exception ends when input is written by systems in the schedule, which is the work on the frame in ADR-0012.

The types behind the names are still those of the library. The engine's own entity, world and system parameter types are the second and third parts of the border.

The macros are declarative, and not derives, by the choice of the maintainer: a derive needs a crate of its own. A declaration is one line after the type.

`component!` stores a component in a table. No type of the engine asked for another kind of storage.
