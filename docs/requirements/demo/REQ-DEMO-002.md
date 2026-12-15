# REQ-DEMO-002: The demo project keeps the component types that its game writes

| Field | Value |
|---|---|
| ID | REQ-DEMO-002 |
| Area | Demo |
| Priority | Medium |
| Status | Verified |
| Source | Issue #795; ADR-0028 |
| Crates | `vibe-demo` |

## Requirement

The file `Components.vtypes` of the demo project SHALL be kept in git and SHALL hold the component types that the demo game describes.

## Rationale

ADR-0028 decides that a game writes the description of its component types into its project, as `Components.vtypes`, that the file is kept in git, and that the demo checks its file in a test. The demo had no such file in git: opening the project wrote one that git neither kept nor ignored, so every session saw it as a change.

## Acceptance criteria

1. `demo/project/Components.vtypes` is in git.
2. A test fails when the file differs from `Game::component_types` of the demo game, and its message says how to write the file again.

## Verification

`req_demo_002_the_project_keeps_the_component_types_that_the_game_writes` in `demo/game/tests/start.rs` reads the file with `ComponentTypes::read` and compares it with the types of `vibe_demo::game`.

## Notes

The components of the demo are registered and not described yet, so the file holds the types of the engine only. When the demo describes them (issue #794), the file is written again with `VIBE_WRITE_COMPONENT_TYPES=$PWD/demo/project/Components.vtypes cargo run -p vibe-demo`.
