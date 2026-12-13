# REQ-PHYS-024: A character controller is read from a scene file

| Field | Value |
|---|---|
| ID | REQ-PHYS-024 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #563; [ADR-0025](../../decisions/ADR-0025-character-controller.md) |
| Crates | `vibe-physics`, `vibe-engine` |

## Requirement

The registry of the engine (`vibe_engine::component_registry`) SHALL give an entity of a scene file a `CharacterController` from an entry named `CharacterController`, with the default of each field that the entry leaves out.

## Rationale

Levels of the demo are made in the editor and stored as scene files. A player placed in a scene must be a character without code of the game, as `RigidBody` and `Collider` are physics without code (REQ-SCENE-003).

## Acceptance criteria

1. A scene with an entity whose `CharacterController` entry has only `max_step_height` spawns without a warning, and the entity has a `CharacterController` with that step height and the defaults of `vibe_physics::CharacterController` for the rest.
2. The entry has a binary encoding, and the component from the bytes is the component from the text.
3. In a `Game` whose scene has a floor and a character 2 m over it, with `RigidBody` `KinematicPositionBased`, a capsule `Collider` and a `CharacterController`, the character stands on the floor within 1 cm and is grounded after 1.5 s of fixed steps.

## Verification

Tests named `req_phys_024_*` in `crates/vibe-engine/tests/character_scene.rs`.
