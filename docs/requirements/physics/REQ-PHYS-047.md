# REQ-PHYS-047: A body slides past the seams of a cooked mesh whatever other edges its triangles have

| Field | Value |
|---|---|
| ID | REQ-PHYS-047 |
| Area | Physics |
| Priority | High |
| Status | Implemented |
| Source | Issue #1725; the tracker #1589 |
| Crates | `vibe-physics` |

## Requirement

The contact of a body with a triangle of a cooked mesh SHALL point only in a direction that the touched part of the triangle admits. In its face that is the normal of the face. On an edge where the surface folds outward it is a direction between the normals of the two faces that meet there, at right angles to the edge. On an edge where the surface is flat or folds inward it is the normal of the face. At a corner of the mesh it is a direction in the round cone about the mean normal of the faces that meet there which reaches the faces that the triangle knows. A point SHALL count as on an edge within 1 mm of it, and as at a corner within 1 mm of the corner itself. A contact whose direction is not admitted SHALL be made again with the nearest direction between the normals of the faces that the triangle knows at the touched part: at a corner that is not the rim of the cone, which is wider than the faces. When the contact then touches another part of the triangle, the rule of that part SHALL decide again. Every contact, query and sweep that is not the contact of a triangle of a cooked mesh SHALL be left to the library unchanged.

## Rationale

A mesh is cooked so that a body slides over the seams between its triangles ([REQ-PHYS-025](REQ-PHYS-025.md)). The library does that with a round cone about the normal of each triangle, as wide as the fold at one of its three edges: the one whose middle between the two normals lies nearest to the direction of the contact. A triangle of the face of a wall has the top of the wall as one edge. For a direction along the wall all three edges are about as near, and a little lean toward the top makes it the top edge: then the cone is the whole half before the face, and the direction along the wall passes.

For a person at the wheel: a car of 1,425 kg that brushed a retaining wall at 37 km/h, with its nose 1.1° down, lost 6.65 of its 10.4 m/s in one step of a sixtieth of a second, at a seam of the face of the wall. One contact did it, 15 mm ahead of the car and 88.9° from the normal of the face. The car stopped as if it had met a post, and did so every few metres along walls, rock faces and barriers of a route. Without the top the same wall let the car pass with 0.02 m/s lost (issue #1725).

The cone does not know which part of the triangle is touched. That part decides: in the face of a wall and at its seams nothing pushes along the wall, whatever the top does one metre higher.

## Acceptance criteria

The wall of criteria 1 to 3 is 0.55 m thick and 1.83 m high, of eight rings a metre apart, cooked: a face, a top, a back and a bottom of two triangles each between two rings. The box is the shell of a car, 2.2 by 1.1 by 4.4 m and 1,425 kg.

1. **Past the seams.** The box slides along the face at 10.4 m/s with its nose 1.1° down and rolled by 0.4°, a corner at the fifth ring. In three steps it loses less than 0.1 m/s. The same with the box level, with the face and the top alone, with the face and the back alone, and with the face alone.
2. **Whatever the fold.** The face with a strip of 0.55 m at its top and at its bottom, folded back by 0°, 15°, 30°, 42.5°, 45°, 60°, 75°, 90° and 120°: the box loses less than 0.1 m/s at each. The library alone lets it pass up to 42.5° and takes 6.1 m/s at 45°.
3. **The wall stays solid.** A ball of 0.1 m goes straight into the face at 10, 20, 30, 45 and 60 m/s, its middle 0.3 m, 50 mm, 10 mm and 1 mm under the top edge, from four distances and with and without continuous collision: none of the 160 is behind the face after half a second. A box of the size of the car with its middle at the height of the top edge is stopped at 15, 30 and 45 m/s.
4. **An edge carries.** Two ridges of 90° lie side by side, each cut by a seam at every metre. A ball of 0.1 m lies on two that are 0.1 m apart, so that each takes it 30° from upright; the shell of a kart lies flat on two that are 1 m apart, the shell of the car on two 1.4 m apart. After two seconds each has moved less than 2 mm to the side and 3 mm down and is at rest, with the ridges at the origin of their collider and 4 km from it along x and z.
5. **One millimetre.** A point 0.9 mm from an edge is on it, one 1.1 mm from it is in the face. The reason for the figure: the library puts a point that is on an edge there to the last digit of `f32`, which 4 km from the origin of a collider is a quarter of a millimetre, and nothing that touches a mesh is so small that one millimetre of its face matters. Criterion 4 shows that an edge carries near and far, and does not hold the figure: with 0.01 mm in its place it passes too. A point within 1 mm of two edges that meet at a sharp angle, 2 and 20 mm from where they meet, is not at the corner.
6. **A kerb still pushes a wheel.** A ball of 0.3 m goes at 3 m/s onto the edge of a step of 88, 105 and 137 mm, which takes it 45°, 49.5° and 57° from upright. Its place and its turn after each of 90 steps are those that the library alone gives, bit for bit. Over the first two it goes on as over a box, to a hundredth of a millimetre, with the faces of the step cut either way; the third throws it back, as a box does, and the two end within 20 mm.
7. **The corner at the end of a kerb.** A ball of 0.3 m goes at 10 m/s past the end of a kerb of 105 mm, its middle 20, 60, 100, 140, 180, 200, 220 and 225 mm beside the kerb, and meets the corner where the top, the side and the end meet. With the seams of all three faces through that corner, and with none of them, it leaves within 1 mm/s of how it leaves the same kerb as a box. That does not hold at every distance. Of the 32 from 195 to 226 mm in steps of 1 mm it fails at one: at 208 mm the ball leaves 96 mm/s otherwise than from the box, with the library alone just as with this requirement. The library stops the swept ball 4 mm earlier before the triangles than before the box, so that it meets the corner a little otherwise (issue #1745). At all 32, cut either way, every place and every turn after each of 30 steps are those that the library alone gives, bit for bit.
8. **What a corner leaves.** At a corner of the mesh the cone admits directions beside the faces: at the top of a wall up to 45° from the middle between the face and the top to every side, also along the wall; at the corner of a block 19.5° past the middle between two of its faces. What the cone refuses loses all of its lean along the wall: 46° from the middle is turned to the middle, though the rim of the cone is 1° away. More than one millimetre from the corner, on the edge, nothing along the wall is admitted. So a body whose deepest point is within 1 mm of a corner of the mesh can still be given a direction there that no face has, as before this requirement; that is rare where triangles are large, and is counted on a route by the scrapes of its acceptance.
9. **Nothing else moves.** A heap of 64 boxes, balls, capsules and cylinders falls onto a floor and onto a ground of triangles that are not cooked. With the dispatcher of this requirement and with the library alone, every place and every turn after each of 300 steps is the same, bit for bit.
10. **The price.** A step of bodies that lie awake on a cooked mesh takes less than a tenth longer than with the library alone. Measured in a release build on a desktop processor of eight cores: 100 boxes on an uneven ground of 3,200 triangles 0.228 ms a step against 0.215 ms, 6% more; 16 karts on the same ground 0.133 ms with and without; one car that scrapes along a wall of 3,192 triangles 0.032 ms against 0.034 ms.
11. **Where it then touches.** A cylinder of 0.24 m leans over the top edge of a wall at a corner of the mesh. The contact of a triangle of the wall's face is refused there, and made again its deepest point lies 39 mm down a flat seam: it is made once more and points along the normal of the face. Every contact of the cylinder has a direction that the part which it touches admits, and none is lost: both triangles of the face that are near still hold it.

## Verification

- Criteria 1 to 3: the tests `req_phys_047_*` in `crates/vibe-physics/tests/seams.rs`.
- Criteria 4, 6 (against a box) and 7: the tests `req_phys_047_*` in `crates/vibe-physics/tests/seams_edges.rs`.
- Criteria 5 and 8: the tests `req_phys_047_*` in `crates/vibe-physics/src/seams/admitted.rs`.
- Criteria 6 and 7 (against the library alone), 9 and 11: the tests `req_phys_047_*` in `crates/vibe-physics/src/seams/tests.rs`.
- Criterion 10: measured by hand, not a test: the figures and the way are in [ADR-0233](../../decisions/ADR-0233-the-touched-part-of-a-triangle-decides-the-direction-of-its-contact.md).

## Notes

Only the triangles of models are cooked today (`ModelTriMesh`); the triangles that a game makes in code are as given until issue #1709 cooks them, and then have this by the same code.

A ball of 0.1 m whose middle is at the height of the top edge of a wall to less than a millimetre goes through the wall in 6 of 56 shots: those from 2.11 m at 30, 40 and 60 m/s. It is the same with and without this requirement, and with and without continuous collision, and one millimetre higher or lower no shot passes. The cause is not found; it has its own line in issue #1725.

The rule of each part and the reason for a dispatcher are in ADR-0233, with what has to be read again when the version of the library moves.
