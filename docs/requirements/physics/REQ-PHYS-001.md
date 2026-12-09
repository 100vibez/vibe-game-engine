# REQ-PHYS-001: The physics plugin registers its systems

| Field | Value |
|---|---|
| ID | REQ-PHYS-001 |
| Area | Physics |
| Priority | Critical |
| Status | Verified |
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

## Notes

**As built (issue #302).** Both plugins add the same systems to the phase `FixedStep`, as one chain (`add_physics` in `crates/vibe-physics/src/plugin.rs`). Since pull requests #313 and #317 there are eleven: `sync_removed_bodies`, `sync_new_bodies`, `sync_new_colliders`, `sync_body_modifiers`, `sync_collision_groups`, `sync_changed_transforms`, `sync_changed_velocities`, `apply_forces`, `physics_step`, `sync_transforms_to_ecs`, `sync_velocities_from_rapier`. They are added once in an app, whichever plugins are added. Every collider asks the library for collision events, and `physics_step` sends `CollisionStarted` and `CollisionStopped` after each step. The tests are `req_phys_001_*` in `crates/vibe-physics/tests/plugin.rs`; criterion 4 is the first test of `crates/vibe-physics/tests/events.rs`.

The rationale above describes the code before this change.
