# REQ-PHYS-005: Colliders are created at the entity's pose and scale

| Field | Value |
|---|---|
| ID | REQ-PHYS-005 |
| Area | Physics |
| Priority | High |
| Status | Proposed |
| Source | Finding #8, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

A collider SHALL be created at its entity's world pose with the entity's scale applied to its shape, whether or not the entity has a rigid body, and independently of system execution order.

## Rationale

Collider-only entities are created at the origin, attachment of a collider to its body depends on which of two systems runs first, and scale is ignored (`crates/vibe-physics/src/systems.rs:104-230`).

## Acceptance criteria

1. A collider-only entity at position (5, 0, 0) blocks a ray cast aimed at (5, 0, 0) and not one aimed at the origin.
2. An entity given a `RigidBody` and a `Collider` in the same frame always ends up with the collider attached to that body.
3. A unit box collider on an entity with scale (2, 1, 1) has half-extents (1, 0.5, 0.5).
4. A collider added to an entity that already has a body is attached to it.

## Verification

Unit tests using ray casts and collider queries against a stepped `PhysicsWorld`.
