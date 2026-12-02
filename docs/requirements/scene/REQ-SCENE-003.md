# REQ-SCENE-003: Scene-authored physics components are spawned

| Field | Value |
|---|---|
| ID | REQ-SCENE-003 |
| Area | Scene |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #3, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-scene`, `vibe-physics` |

## Requirement

Physics components written in a scene document SHALL be spawned as the `vibe-physics` component types, using one schema shared by the scene builder, the spawner and the physics crate.

## Rationale

The spawner matches component names in a hard-coded list of renderer types and drops everything else, including `RigidBody` and `Collider` (`crates/vibe-scene/src/spawner.rs:242`). The scene builder's physics schema also differs from the `vibe_physics` types.

## Acceptance criteria

1. A scene entity with `RigidBody` and `Collider` components spawns an ECS entity carrying the corresponding `vibe-physics` components.
2. A scene built with the scene builder's physics helpers round-trips through JSON and spawns without loss.
3. A component name the spawner does not know is reported as a warning naming the entity and component.
4. `vibe-scene` does not need a hard-coded list of physics types; components are resolved through the component registry.

## Verification

Integration test loading a scene with a dynamic body and a static collider and asserting the spawned components.
