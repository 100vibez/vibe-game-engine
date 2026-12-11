# REQ-PHYS-004: Changes to ECS components reach the physics world

| Field | Value |
|---|---|
| ID | REQ-PHYS-004 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Finding #7, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

Changes made to physics-related components after creation SHALL be applied to the corresponding rapier body before the next step.

## Rationale

Synchronisation from the ECS happens only when a body is created (`crates/vibe-physics/src/systems.rs:23-101,512-536`). Initial velocity is ignored, kinematic bodies cannot be driven, and edits to `Transform` are overwritten by the write-back.

The rationale describes the code before issue #311.

## Acceptance criteria

1. A body spawned with a non-zero `Velocity` moves with that velocity in the first step.
2. Changing the `Transform` of a kinematic body moves the body and pushes dynamic bodies in its path.
3. Changing the `Transform` of a dynamic body teleports it; the next write-back does not restore the old pose.
4. Changing `Velocity` on an existing body takes effect in the next step.
5. Unchanged components cause no writes to rapier (change detection is used).

## Verification

Tests named `req_phys_004_*` in `crates/vibe-physics/tests/changes.rs`, with a `vibe_core::App` and a physics plugin. Each changes a component after creation and runs fixed steps. Criterion 5 is tested with a body that rests: the library puts it to sleep, which a write would prevent, and its `Transform` and `Velocity` do not count as changed.

## Notes

**As built (issue #311).** The simulation writes `Transform` and `Velocity` itself, so the change flag of a component does not say who changed it. Physics keeps the values it saw or wrote last for each entity with a body or a collider. A component with other values was changed by the game. The write-back writes a component only when the value differs.

Also applied, beyond the criteria: a changed `RigidBodyType` changes the kind of the body, a changed scale resizes the collider, a collider without a body and a static body follow their `Transform`, and a body that is created after its `Velocity` starts with it. A changed `Collider` was done in issue #306.

A `Velocity` of zero that is added to an entity whose body exists already is not applied, so that a game can add the component to read the velocity without stopping the body.

Not covered: a change of the `Transform` of a parent does not move the body or the collider of a child. The requirement speaks of the components of the entity. `GravityScale`, `Damping`, `LockedAxes`, `Ccd` and `CollisionGroups` are REQ-PHYS-008 and REQ-PHYS-009.
