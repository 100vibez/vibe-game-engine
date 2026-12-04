# REQ-PHYS-011: Bodies and colliders follow the components of their entity

| Field | Value |
|---|---|
| ID | REQ-PHYS-011 |
| Area | Physics |
| Priority | High |
| Status | Proposed |
| Source | Issue #50; `crates/vibe-physics/src/systems.rs` (`sync_new_colliders`, `sync_removed_bodies`) |
| Crates | `vibe-physics` |

## Requirement

After the physics systems have run, the physics world SHALL hold one body for each entity that has `RigidBodyType`, one collider for each entity that has `Collider`, the collider attached to the body when the entity has both, and nothing for any other entity, whatever the order in which the components were added and removed.

## Rationale

Three cases break this today.

- **A body added after the collider.** `sync_new_colliders` visits an entity only when `Collider` was added, and skips it when `entity_to_collider` already has it. It looks up the body at that moment. When `RigidBodyType` is added in a later update, `sync_new_bodies` creates the body and nothing attaches the existing collider to it. The body has no shape, and the collider stays where it was.
- **A body removed while the collider stays.** `sync_removed_bodies` calls rapier's `bodies.remove` with the flag that also removes the colliders attached to the body. The function then removes the entity from `entity_to_body` and `body_to_entity` only. `entity_to_collider` and `collider_to_entity` keep a handle to a collider that no longer exists. The entity still has its `Collider` component and never gets a collider again, because `sync_new_colliders` skips an entity that is in `entity_to_collider`.
- **A despawned entity when the removal system is not registered.** `PhysicsPlugin` registers no system (REQ-PHYS-001), and the `physics-demo` example does not add `sync_removed_bodies`. Its reset despawns entities and leaves their bodies in rapier. `systems.rs` has no tests, so nothing checks removal.

REQ-PHYS-005 covers a body and a collider added in the same frame, and a collider added to an entity that already has a body. It does not cover these cases.

## Acceptance criteria

1. An entity has a `Collider`. `RigidBodyType` is added in a later update. After that update the parent of the entity's rapier collider is the entity's rapier body.
2. An entity has both components. `RigidBodyType` is removed and `Collider` stays. After the update `PhysicsWorld::body_handle` returns `None`, `PhysicsWorld::collider_handle` returns a handle that exists in `PhysicsWorld::colliders`, and that collider has no parent.
3. In the case of criterion 2, a ray cast aimed at the entity hits the entity.
4. In the case of criterion 2, `RigidBodyType` is added again in a later update. The entity has a new body and its collider is attached to it.
5. An entity has both components. `Collider` is removed and `RigidBodyType` stays. The body remains, it has no collider, and `collider_handle` returns `None`.
6. An entity with both components is despawned. After the update the numbers of bodies and of colliders in the physics world are what they were before the entity was spawned, and `body_handle` and `collider_handle` return `None` for it.
7. After every case above, each handle that `body_handle` or `collider_handle` returns exists in the rapier set, and `body_entity` and `collider_entity` return `None` for a handle that was removed.
8. An app with only `PhysicsPlugin` added meets criterion 6: the game registers no system by hand.

## Verification

Tests to be written in `crates/vibe-physics/tests/lifecycle.rs`, named `req_phys_011_*`. Each adds and removes components on a `bevy_ecs` world, runs the physics systems once per change and asserts the handles, the parent of the collider and the sizes of the rapier sets. Criterion 8 uses a `vibe_core::App` with `PhysicsPlugin`.

## Notes

Design choice in criterion 2: the collider stays and becomes a collider without a body, at the pose of the entity (REQ-PHYS-005). A collider without a body is already a valid state: it is what an entity with a `Collider` and no `RigidBodyType` gets. The alternative is to remove the collider together with the body and to create it again when a body returns; then an entity with only a `Collider` would behave differently depending on its history.

Criterion 8 depends on REQ-PHYS-001. Criterion 3 depends on REQ-PHYS-005 when the entity is not at the origin.

The `physics-demo` example needs no requirement of its own: once REQ-PHYS-001 is implemented it should rely on the plugin and drop its own list of systems.
