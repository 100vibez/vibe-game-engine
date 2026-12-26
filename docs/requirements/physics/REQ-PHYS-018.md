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
7. A cast of 1, 10, 100 or 400 m gives the distance to 1 mm, and none misses, near the origin of the world, for a sphere, a capsule, a box and a cylinder that are moved straight at the collider or at a slant, turned or not:
   - onto a side of a box or of a mesh of two triangles that is 4 to 1000 m long, also at the seam of the triangles and of squares of 1 m, up to 75° from the normal;
   - onto a sphere, the round side of a capsule and of a cylinder, and the flat top of a cylinder and of a convex hull, 2, 10 and 100 m across;
   - for a sphere, onto the side of a cone 2, 10 and 50 m across, and onto the edges and corners of a box of 4, 100 and 1000 m, also where the cast keeps a distance.
   A plate that comes down over the edge of a side, level or leaning by a part of a degree, touches the edge. In 2D the criterion holds for a circle and a box onto a box and onto a line, and at the end of a line that slopes by up to 30°.
8. No hit is farther than the cast may go. The point of the hit is on the collider, and the normal is that of the collider there.

## Verification

Tests named `req_phys_018_*` in `crates/vibe-physics/tests/shape_casts.rs`, one for each criterion. Each builds colliders without bodies in a `vibe_core::App` with `PhysicsPlugin`, runs one step and compares the hit with the value computed from the shapes. The filters of a shape cast are tested with REQ-PHYS-017.

Criteria 7 and 8: tests named `req_phys_018_*` in `crates/vibe-physics/src/cast/tests.rs`, in the files beside it in `tests/`, and in `tests_2d.rs`. They compare with the distance computed in `f64` without the search. Those onto round sides and hulls (`tests/uncut.rs`) measure the library alone in the same casts and print both. `tests/random.rs` casts 42,000 random pairs, and 504,000 in a test that is ignored by default. `shape_casts.rs` casts a sphere through `PhysicsWorld` onto sides of 100 m, and onto a box, a mesh and a hull that are turned and scaled, at the origin and 1.3 km from it.

## Notes

A shape that starts in a collider hits it at distance 0, as in two of the three engines that were looked at. The third leaves such a collider out instead. A character that stands on the ground and casts its capsule down therefore gets the ground at distance 0.

The shape is built for each call. For a sphere, a capsule or a box this is small; a convex hull is computed again each time.

Criterion 7 is for places near the origin. A place in the world is itself an `f32`, which has steps of 0.06 mm at 1 km. A shape that starts deep in a collider, so that the two overlap by more than their radii, gets the answer of the library, as before (#1497); so does a mesh that is cast. [ADR-0025](../../decisions/ADR-0025-character-controller.md), fourth amendment of 26 December 2026, has the reasons and the numbers.
