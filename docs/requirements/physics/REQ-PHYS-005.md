# REQ-PHYS-005: Colliders are created at the entity's pose and scale

| Field | Value |
|---|---|
| ID | REQ-PHYS-005 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Finding #8, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

A collider SHALL be created at its entity's world pose with the entity's scale applied to its shape, whether or not the entity has a rigid body, and independently of system execution order.

## Rationale

Collider-only entities are created at the origin, attachment of a collider to its body depends on which of two systems runs first, and scale is ignored (`crates/vibe-physics/src/systems.rs:104-230`).

The rationale describes the code before issue #306.

## Acceptance criteria

1. A collider-only entity with identity local collider pose at position (5, 0, 0) blocks a ray cast aimed at (5, 0, 0) and not one aimed at the origin.
2. An entity given a `RigidBody` and a `Collider` in the same frame always ends up with the collider attached to that body.
3. A unit box collider on an entity with scale (2, 1, 1) has half-extents (1, 0.5, 0.5).
4. A collider added to an entity that already has a body is attached to it.

## Verification

Tests named `req_phys_005_*` in `crates/vibe-physics/tests/poses.rs`, with a `vibe_core::App` and `PhysicsPlugin`. They use ray casts and read the collider of the library after one step. Two more are in `crates/vibe-physics/src/place.rs`.

## Notes

**As built (issue #306).** The world pose is computed by physics from the `Transform` of the entity and of its parents, because the fixed step runs before the frame computes `GlobalTransform`. The same holds for the pose at which a body is created. An entity without a `Transform` is where its parent is, or at the origin.

The scale is the scale of the entity in the world. A round shape with a scale that differs between the axes becomes a convex shape with flat faces. The dimensions use absolute scale. REQ-PHYS-034 adds the local turn after scaling and uses signed scale for the displacement.

Criterion 2 is tested with the two systems in both orders. A body that is created attaches the collider that the entity has already, and a collider that is created is attached to the body that is there.

Not in this requirement: a later change of the pose or the scale of the entity does not move or resize a collider that exists. That is REQ-PHYS-004.
