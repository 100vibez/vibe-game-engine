# REQ-PHYS-016: A ray cast gives the entity, the point, the distance and the normal of its first hit

| Field | Value |
|---|---|
| ID | REQ-PHYS-016 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #562; item G4 of `devlog/roadmap/demo-game.md` (tracker #558); `crates/vibe-physics/src/world.rs` (`ray_cast`) |
| Crates | `vibe-physics` |

## Requirement

A ray cast of `PhysicsWorld` SHALL return the first collider on the ray with its entity, the point where the ray hits it, the distance from the origin in world units and the normal of the surface at that point, pointing out of the collider, and it SHALL be callable from a system of the game through the resource `PhysicsWorld`.

## Rationale

`PhysicsWorld::ray_cast` returned `RayHit` with a `normal` that was always zero. A game needs the normal to place a thing on a surface, to tell a floor from a wall, and for the ground under a character. The distance was measured in lengths of the direction, so it was in world units only for a direction of length one.

The rationale describes the code before issue #562.

## Acceptance criteria

1. A ray along -x onto a face of a box at the origin, not turned, with half size 1, gives the normal (1, 0, 0) ± 0.001, the point on the face and the distance from the origin of the ray to it.
2. With the box turned 45° about y, the normal is the normal of the face that the ray meets, turned with the box.
3. A ray straight down onto a sphere gives the normal from the centre of the sphere through the point, of length one, and that point.
4. A direction of length 10 gives the same distance as one of length 1, and the maximum distance is in world units: a collider 5 away is not hit with a maximum of 4.9.
5. A direction that is zero or not finite gives no hit.
6. A ray that starts inside a box hits it at distance 0 with a zero normal when `solid` is set, and hits its surface on the way out when it is not.
7. A system in the phase `Update` that takes `Res<PhysicsWorld>` gets the hit with its normal.

## Verification

Tests named `req_phys_016_*` in `crates/vibe-physics/tests/queries.rs`, one for each criterion, criteria 4 and 5 in one test. Each builds colliders without bodies in a `vibe_core::App` with `PhysicsPlugin`, runs one step and compares the hit with the value computed from the shape.

## Notes

The signature of `ray_cast` stays as it was, so the tests and the code that use it need no change. It meets every collider, sensors included, whatever its groups, as REQ-PHYS-009, criterion 8 asks. The filters are REQ-PHYS-017.

The library gives the normal of the surface where the ray meets it. On an edge of a box it gives the normal of one of the two faces; criterion 2 casts the ray off the edge.
