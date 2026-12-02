# REQ-PHYS-001: The physics plugin registers its systems

| Field | Value |
|---|---|
| ID | REQ-PHYS-001 |
| Area | Physics |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #3, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

Adding `PhysicsPlugin` to an app SHALL register every physics system in a defined order: create bodies and colliders, apply forces, step, write results back to the ECS.

## Rationale

`PhysicsPlugin::build` inserts resources and registers no systems (`crates/vibe-physics/src/plugin.rs:42`). The systems exist and are never called.

## Acceptance criteria

1. An app with only `PhysicsPlugin` added moves a dynamic body under gravity when the app is updated.
2. The order of the physics systems is fixed by the schedule and does not depend on registration order.
3. `PhysicsPluginWithConfig` registers the same systems as `PhysicsPlugin`.
4. Collision start and stop events are emitted for two bodies that come into contact and separate.

## Verification

Integration test stepping an app with a falling body onto a static collider and asserting its position and the collision events.
