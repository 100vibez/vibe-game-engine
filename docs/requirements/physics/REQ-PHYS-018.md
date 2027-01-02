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
   - onto a sphere, the round side of a capsule and of a cylinder, and the flat top of a cylinder and of a convex hull, 2, 10 and 100 m across, up to 45° from the normal;
   - for a sphere of 0.2 or 0.8 m, onto a sphere of 0.8 m to 1 km, up to a hit that only grazes it;
   - for a sphere, onto the side of a cone 2, 10 and 50 m across, and onto the edges and corners of a box of 4, 100 and 1000 m, also where the cast keeps a distance.
   A way that nearly goes along a round side, or along the top of a cylinder or a hull, 80° to 89.9° from the normal, ends no more than 0.03 mm before the surface and 0.01 mm past it on colliders of up to 100 m, and 0.3 mm before and 0.06 mm past it at 1 km, measured across the surface. Along the way it is that divided by the sine of the angle between the way and the surface.
   A plate that comes down over the edge of a side, level or leaning by a part of a degree, touches the edge. In 2D the criterion holds for a circle and a box onto a box and onto a line, and at the end of a line that slopes by up to 30°.
8. No hit is farther than the cast may go. The point of the hit is on the collider, and the normal is that of the collider there: to 1° for a shape that keeps 2 cm, as a character does. On the round side of a cylinder it is to 2° at 100 m across (1.6° measured) and to 5° at 1 km (4.3° measured).

## Verification

Tests named `req_phys_018_*` in `crates/vibe-physics/tests/shape_casts.rs`, one for each criterion. Each builds colliders without bodies in a `vibe_core::App` with `PhysicsPlugin`, runs one step and compares the hit with the value computed from the shapes. The filters of a shape cast are tested with REQ-PHYS-017.

Criteria 7 and 8: tests named `req_phys_018_*` in `crates/vibe-physics/src/cast/tests.rs`, in the files beside it in `tests/`, and in `tests_2d.rs`. They compare with the distance computed in `f64` without the search. `tests/grazing.rs` has the ways that nearly go along a surface. Those onto round sides and hulls (`tests/uncut.rs`) measure the library alone in the same casts and print both. `tests/random.rs` casts 42,000 random pairs, and 504,000 in a test that is ignored by default. It is no independent check: the distance at the stop is searched by the same code. `shape_casts.rs` casts a sphere through `PhysicsWorld` onto sides of 100 m, and onto a box, a mesh and a hull that are turned and scaled, at the origin and 1.3 km from it.

## Notes

A shape that starts in a collider hits it at distance 0, as in two of the three engines that were looked at. The third leaves such a collider out instead. A character that stands on the ground and casts its capsule down therefore gets the ground at distance 0.

A shape that starts in several triangles of one mesh meets each of them at distance 0. The hit is then that of the triangle that is nearest to the middle of the shape, and of several as near that of the triangle with the lowest number: beside the triangle that the shape lies in, the point of a triangle is on an edge, and the normal from there rises over the face, so that a wheel took a wall for ground (the review of pull request 1730; [REQ-PHYS-046](REQ-PHYS-046.md), criterion 8, has the same rule for a grid of heights). A cast that meets the mesh after its start, and a mesh of one triangle, give what they gave before, to the bit (`tests/mesh_starts.rs`). What counts is the nearest place of the triangle itself, not the place of the hit: of a capsule, a box or a cylinder that is where the shape lies deepest, which can be far from its middle. A capsule 0.10 m from a wall and 0.20 m over a floor touches the wall 0.6 m above its middle, and by the place of the hit it got the floor (`tests/shape_starts.rs`, all shapes). Which triangle is the nearest is decided without rounding. Each distance is first found in 64 bits as two numbers that it lies between whatever was rounded: the length to a place of the triangle, and the least that its corners are away along one direction (`cast/nearest.rs` has the argument, `tests/bounds.rs` holds it against the exact distance). Where these leave more than one triangle open, the squares of the distances are compared as fractions of whole numbers of any length, which every `f32` can be written as. So the answer depends on where the surfaces are, and not on how a file writes them: the first corner, the winding, the diagonal, how a face is cut, or how thin the triangles are. A floor and a wall in 3,000 places, each written in eight ways, have one answer each (`tests/ways_to_write.rs`).

Three things are outside that. Two surfaces that are exactly as near go by the lowest number, which is the order of the faces in the file. The middle of the shape is itself an `f32` in the frame of the mesh, so the comparison is exact for that place and not for the one before the rounding. And whether a triangle is touched at all, and the place and the normal of the hit, come from the cast against that triangle alone. In 2D a mesh is searched as before.

A cast that begins in a mesh costs more than before this rule, and one that begins above it as much as before. Measured with the release build on a level mesh, medians of four runs on each side in mirrored order, at the full clock of a desktop processor of 2018 (`tests/mesh_start_cost.rs`), for a ball of 0.3 m and squares of two triangles:

| Squares | The foot of the middle | Before | Now |
| --- | --- | --- | --- |
| 0.25 m | in a triangle | 1.8 µs | 4.6 µs |
| 0.25 m | on a line between two | 2.0 µs | 8.5 µs |
| 0.25 m | on a corner of six | 2.9 µs | 14.8 µs |
| 0.1 m | in a triangle | 3.9 µs | 16.5 µs |
| 0.1 m | on a line between two | 3.5 µs | 18.5 µs |
| 0.1 m | on a corner of six | 2.0 µs | 22.0 µs |
| strips, 1.25 cm by 25 cm | in a triangle | 15.2 µs | 55.0 µs |
| strips, 1.25 cm by 25 cm | on a line between two | 15.7 µs | 59.3 µs |
| strips, 1.25 cm by 25 cm | on a corner of six | 22.2 µs | 80.3 µs |

Most of the rest is the distance to each triangle around the shape, so many small triangles cost the most, as on a road cut into strips. The comparison without rounding is asked only where several triangles are left open: on a level ground never with the foot in a triangle, and always on a line or a corner; on ground with slopes for 3 to 13 casts of 100, and on a road of strips with slopes for 11 to 46 (`cast/tests/asked.rs`). A possible later step is to keep the digits of the whole numbers without memory from the heap. The wheels of a vehicle are cast against each triangle by itself and do not go this way: a step with a car whose wheels work takes the same as before, within 2 %, and 3 % more on the strips.

The shape is built for each call. For a sphere, a capsule or a box this is small; a convex hull is computed again each time.

A cast onto a round side, or onto the top of a cylinder or a hull, stops within a tolerance of the surface: 0.001 mm, and for a cylinder or a cone 0.024 mm more at 100 m and 0.24 mm at 1 km. Past the surface it goes only by the rounding of the points of the collider in `f32`: by 0.003 mm at 100 m and 0.03 mm at 1 km. Along a way at 1° to the top of a cylinder of 100 m that is up to 1.2 mm early, and at 0.1° 11 mm. On its round side it is 1.5 and 13 mm early, and 0.1 and 1.6 mm late. Onto a box or a mesh the distance is exact at any angle.

Criterion 7 is for places near the origin. A place in the world is itself an `f32`, which has steps of 0.06 mm at 1 km. A shape that starts deep in a collider, so that the two overlap by more than their radii, gets the answer of the library, as before (#1497); so does a mesh that is cast. [ADR-0025](../../decisions/ADR-0025-character-controller.md), fourth amendment of 26 December 2026, has the reasons and the numbers.
