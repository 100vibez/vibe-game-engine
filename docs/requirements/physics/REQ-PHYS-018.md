# REQ-PHYS-018: A shape cast gives the first collider that a moving shape touches

| Field | Value |
|---|---|
| ID | REQ-PHYS-018 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #562; item G4 of `devlog/roadmap/demo-game.md` (tracker #558) |
| Crates | `vibe-physics` |

## Requirement

`PhysicsWorld::shape_cast` SHALL move any shape of `ColliderShape`, at a given position and rotation, in a straight line, and SHALL return the first collider that it touches with its entity, the distance the shape moved before it touched (the time of impact at a speed of one), the point of the collider that it touches and the normal of the surface of the collider at that point.

## Rationale

There was no shape cast. A ray is a line; a character is a capsule. To find the ground under a character, to see whether a box fits where it is put, or whether a thing can be carried through a door, a game moves a shape and asks what it meets first.

## Acceptance criteria

1. A sphere of radius 0.5 moved down from 3.5 over the top of a box hits it at distance 3.5 ± 0.001, at the point under its centre, with the normal (0, 1, 0). With a maximum distance of 3.4 it hits nothing.
2. A sphere of radius 0.5 moved along -x at height 0.5 onto a sphere of radius 1 at the origin hits it where the centres are 1.5 apart, with the normal and the point on the line between the centres.
3. A capsule of radius 0.25 moved along +x hits a wall 6.5 away at distance 6.25, with the normal (-1, 0, 0). The same capsule moved beside the wall, 1.25 from it, hits nothing.
4. A box turned 45° about z and moved down onto a floor hits it at the distance of its lowest corner, so the rotation is used.
5. A shape that touches or overlaps a collider where it starts hits that collider at distance 0.
6. A shape that the library cannot build (REQ-PHYS-012) and a direction that is zero give no hit. The length of a direction that is not zero does not change the distance.

## Verification

Tests named `req_phys_018_*` in `crates/vibe-physics/tests/shape_casts.rs`, one for each criterion. Each builds colliders without bodies in a `vibe_core::App` with `PhysicsPlugin`, runs one step and compares the hit with the value computed from the shapes. The filters of a shape cast are tested with REQ-PHYS-017.

## Notes

A shape that starts in a collider hits it at distance 0, as in Godot (`cast_motion`) and Unreal (a sweep that starts in penetration). Unity's `SphereCast` leaves such a collider out instead. A character that stands on the ground and casts its capsule down therefore gets the ground at distance 0.

The shape is built for each call. For a sphere, a capsule or a box this is small; a convex hull is computed again each time.
