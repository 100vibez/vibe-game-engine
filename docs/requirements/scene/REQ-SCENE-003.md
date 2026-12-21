# REQ-SCENE-003: Scene-authored physics components are spawned

| Field | Value |
|---|---|
| ID | REQ-SCENE-003 |
| Area | Scene |
| Priority | Critical |
| Status | Verified |
| Source | Finding #3, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-scene`, `vibe-physics` |

## Requirement

Physics components written in a scene document SHALL be spawned as the `vibe-physics` component types, using one schema shared by the scene builder, the spawner and the physics crate.

## Rationale

This describes the code before the change. The spawner matches component names in a hard-coded list of renderer types and drops everything else, including `RigidBody` and `Collider` (`crates/vibe-scene/src/spawner.rs:242`). The scene builder's physics schema also differs from the `vibe_physics` types.

## Acceptance criteria

1. A scene entity with `RigidBody` and `Collider` components spawns an ECS entity carrying the corresponding `vibe-physics` components.
2. A scene built with the scene builder's physics helpers round-trips through JSON and spawns without loss.
3. A component name the spawner does not know is reported as a warning naming the entity and component.
4. `vibe-scene` does not need a hard-coded list of physics types; components are resolved through the component registry.

## Verification

Tests named `req_scene_003_*` in `crates/vibe-engine/tests/scene_components.rs`, with the registry of the engine. A scene file with a dynamic body with a box collider and a static body with a sphere collider spawns the `vibe-physics` components, with the values of the file and the defaults of the physics crate for the fields that the file leaves out (criterion 1); the same holds for the initial scene of a `Game`. A scene made with every body type and every collider helper of the builder is written as JSON, read and spawned, and every value is compared; the shape that the builder writes is compared with the one that the physics crate writes (criterion 2). An entity with a name that is not registered gives one warning with the entity and the component (criterion 3). In a world without the registry of the engine, the two physics names are unknown: `vibe-scene` has no physics type and no dependency on `vibe-physics` (criterion 4).

## Notes

The one schema is that of `vibe_physics::RigidBodyType` and `vibe_physics::Collider`. `vibe_engine::component_registry` registers them as `RigidBody` and `Collider`. The scene builder keeps its own two enums, because `vibe-scene` does not depend on the physics crate; the test of criterion 2 keeps them equal to the physics types.

**The builder wrote another shape before**: a collider as `{ "type": "Box", "half_x": ... }`. A scene file that was written with it is not read as a collider; it gives a warning. No scene file of the repository has a physics component.

A collider of a scene may leave out every field but `shape`.

The entity carries the components. That the body is simulated is REQ-PHYS-001: the physics plugins add the systems that simulate it (issue #302).

REQ-SCENE-050 and ADR-0165 extend the 3D Collider data and builder with local position and rotation. An omitted pose keeps the shape centred in the entity as before.
