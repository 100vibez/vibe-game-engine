# REQ-EDITOR-214: A component of the game names the kind of its entity

| Field | Value |
|---|---|
| ID | REQ-EDITOR-214 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Inspector" |
| Crates | `vibe-editor` |

## Requirement

The kind written under the name of an entity in the Inspector SHALL be the name of a component of the game when the entity has one and the engine's components give it no kind of its own.

## Rationale

The demo's Gate, a collider with a `Door` of the game, was "Collider" under its name: true, and not what the user calls it. A camera, a light, a sky or a character is told best by that kind; a collider, a mesh, a sprite or an entity with only data is told better by what the game made it for.

## Acceptance criteria

1. An entity with a camera, a light, a sky or a character controller keeps that kind, also with components of the game.
2. Otherwise, an entity with a component that the engine does not describe is of the kind of that component, in words ("Door"); with several, of the first by name.
3. An entity with neither keeps the kind of REQ-EDITOR-125 (mesh, sprite, tile layer, collider, empty, entity).

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 3 | `req_editor_214_a_component_of_the_game_names_the_kind` in `crates/vibe-editor/tests/inspector/grid.rs` |
