# REQ-PHYS-009: Collision groups decide which colliders touch

| Field | Value |
|---|---|
| ID | REQ-PHYS-009 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #50; `crates/vibe-physics/src/components.rs` (`CollisionGroups`), `crates/vibe-physics/src/systems.rs`, now `sync.rs` (`sync_new_colliders`) |
| Crates | `vibe-physics` |

## Requirement

Two colliders SHALL interact only if the `memberships` of each have at least one bit in common with the `filters` of the other, where an entity without a `CollisionGroups` component counts as having all bits set in both.

## Rationale

`CollisionGroups` is defined in `components.rs` and exported from the crate root and the crate prelude. No system reads it. `sync_new_colliders` builds the rapier collider from the `Collider` component alone, so every collider touches every other collider. A game cannot, for example, let its player pass through its own projectiles without changing the rapier collider through `PhysicsWorld::colliders_mut`.

## Acceptance criteria

1. A dynamic ball with `CollisionGroups::new(0b01, 0b10)` comes to rest on a static ground with `CollisionGroups::new(0b10, 0b01)`.
2. The same ball falls through a ground with `CollisionGroups::new(0b10, 0b10)`: the filter of the ground does not contain the membership of the ball.
3. A ball with `CollisionGroups::new(0b01, 0b01)` falls through a ground with `CollisionGroups::new(0b10, 0b01)`: the filter of the ball does not contain the membership of the ground.
4. An entity without the component interacts with every collider whose filter is not zero.
5. A pair that does not interact produces no contact force and no collision event.
6. Adding, changing or removing the component after the collider was created takes effect in the next step.
7. The component has the same effect on a collider whose entity has no `RigidBodyType`.
8. `PhysicsWorld::ray_cast` and `PhysicsWorld::point_intersections` return the same results with and without the component.

## Verification

Tests named `req_phys_009_*` in `crates/vibe-physics/tests/collision_groups.rs`. Each drops a ball on a ground in a `vibe_core::App` with `PhysicsPlugin`, runs a fixed number of steps and asserts the height of the ball. The test of criterion 6 changes the groups under a ball that the library has put to sleep.

## Notes

The rule is the one of rapier's `InteractionGroups`. The part of criterion 5 about events needs the collision events of REQ-PHYS-001. Criterion 6 is a case of REQ-PHYS-004.

Criterion 8 keeps queries out of this requirement. A filter for ray casts would be its own requirement.
