# REQ-PHYS-008: Gravity scale, damping, locked axes and CCD are applied to the body

| Field | Value |
|---|---|
| ID | REQ-PHYS-008 |
| Area | Physics |
| Priority | High |
| Status | Implemented |
| Source | Issue #50; `crates/vibe-physics/src/components.rs`, `crates/vibe-physics/src/systems.rs` |
| Crates | `vibe-physics` |

## Requirement

The `GravityScale`, `Damping`, `LockedAxes` and `Ccd` components of an entity SHALL be applied to the entity's rapier body before the next physics step.

## Rationale

`components.rs` defines the four components, and the crate exports them from its root and from its prelude. `vibe_engine::prelude` exports `GravityScale` and `Damping`. No system in `systems.rs` has any of them in a query: `sync_new_bodies` builds the body from `RigidBodyType` and `Transform` only. A game can add the components and nothing changes. The only way to get the effect today is to change the rapier body through `PhysicsWorld::bodies_mut`.

## Acceptance criteria

1. With gravity (0, -9.81, 0), a dynamic body with `GravityScale(0.0)` has a vertical velocity of 0 after 60 steps, and a body with `GravityScale(2.0)` has twice the vertical velocity (± 1%) of a body without the component.
2. With no gravity, a body that moves at 10 m/s and has `Damping::new(1.0, 0.0)` moves slower than 5 m/s after one simulated second. A body without the component still moves at 10 m/s (± 1%).
3. With no gravity, a body that spins and has `Damping::new(0.0, 1.0)` has less than half of its angular speed after one simulated second.
4. A dynamic body whose `LockedAxes` locks the Y translation keeps its height under gravity for 60 steps.
5. A dynamic body with `LockedAxes::rotation_locked()` has an angular velocity of zero after a torque impulse and one step.
6. The rapier body of an entity with `Ccd::Enabled` reports `is_ccd_enabled() == true`. With `Ccd::Disabled`, or without the component, it reports `false`.
7. A sphere of radius 0.1 with `Ccd::Enabled` that moves at 100 m/s towards a static box 0.1 thick is on the near side of the box after the step in which it reaches it.
8. Each component takes effect whether it is added together with `RigidBodyType`, added in a later update, or changed in a later update. The next step uses the new value.
9. Removing a component restores the default: gravity scale 1, no damping, no locked axis, CCD off.
10. A component on an entity without `RigidBodyType` has no effect and causes no panic.
11. With the `2d` feature, criteria 1 to 6 and 8 to 10 hold with the 2D `LockedAxes` (`translation_x`, `translation_y`, `rotation`).

## Verification

Tests named `req_phys_008_*` in `crates/vibe-physics/tests/body_modifiers.rs`, for criteria 1 to 10. Each uses a `vibe_core::App` with a physics plugin, runs a known number of fixed steps and asserts the velocity or the position of the rapier body. Criterion 11 has no test: it waits for the 2D job of REQ-PHYS-007, and 2D is designed as a whole first (#373, ADR-0014).

## Notes

Criteria 8 and 9 are the case of REQ-PHYS-004 for these four components. Criterion 5 uses `ExternalImpulse`, which works today.

`CollisionGroups` and `Sensor` are also read by no system. They act on the collider and are covered by REQ-PHYS-009 and REQ-PHYS-010.

**As built (issue #316).** A new body gets the four components when it is created. `sync_body_modifiers` writes one that was added or changed, and the default for one that was removed. The test of criterion 7 also runs the same body without the wall and asserts that it is far past the place of the wall, so that the test cannot pass for another reason. Until issue #398 that run was the same body without CCD, which passed the wall. Since rapier 0.35 the library stops a fast body at a fixed collider with or without CCD, and `Ccd::Enabled` also keeps it from passing through a body that moves.

Beyond the criteria: a body that moves on an axis when the axis is locked stops on it. The library alone would stop pushing it and let it keep its speed.

The status is `Implemented` and not `Verified` because of criterion 11.

Alternative: remove the components that are not wanted yet, so that the crate exports nothing without an effect. This requirement assumes that all four are wanted, because rapier supports each of them directly.
