# REQ-PHYS-049: A closed mesh pushes only to its outer side

| Field | Value |
|---|---|
| ID | REQ-PHYS-049 |
| Area | Physics |
| Priority | High |
| Status | Implemented |
| Source | Issue #1751; the drive of #1589 |
| Crates | `vibe-physics`, `vibe-engine` |

## Requirement

A cooked mesh that is closed SHALL push a body only to the side that the front of its triangles looks to. A cooked mesh that is not closed SHALL push to both sides.

A mesh is closed when each edge of each of its triangles belongs to exactly one other triangle, which is wound the other way along it, and when every part of the mesh has a volume above zero, counted by the way its triangles are wound. A part is what hangs together by edges. A volume that is no more than what rounding can make of the numbers it is counted from is no volume. The vertices at the same place are joined before, as in all cooking ([REQ-PHYS-025](REQ-PHYS-025.md)); zero and the zero with a sign are the same place.

Where a model places a mesh mirrored, its triangles SHALL be wound back, so that their front stays the outer side.

## Rationale

Every mesh was cooked so that its triangles push to both sides. That is right for a ground or a wall of one layer. It is wrong at the end of a wall that is a closed body: the face at that end looks along the way of a car that comes along the wall. When the nose of the car has passed the end, it is behind that face, and nearer to it than to the face of the wall that it is pressed against. The back of the end face then pushed against the way of the car.

For a person at the wheel: with the wheel held into a wall, the car lost 15 to 17 m/s in a tenth of a second at the place where the wall ends and nothing stands in the way. It was so at the free end of every wall, rock and barrier.

A body behind a face of a closed mesh is in the mesh. The face that it is nearest to from outside is the one that should push it, and that one pushes to its front.

## Acceptance criteria

1. **Past the end.** The shell of a car, 2.2 by 1.1 by 4.4 m and 1,425 kg, slides at 28 m/s along a closed wall of 40 m, 0.55 m thick and with a ring of corners at every metre. It is pressed against the wall with 7,000 N and turned toward it by 0°, 0.5°, 1.5° and 3°, from four places each. From 12 m before the end of the wall until it is past it, it loses less than 1 m/s in any six steps of a sixtieth of a second. With two sides it lost 24.6 to 25.3 m/s; the same wall without a face at its ends takes 0.5 to 0.7.
2. **What is closed.** A block is closed at the origin and 4 km from it, and so are two blocks that do not touch, and a wall of which every triangle has corners of its own, as a file of a model has them, also when a zero of one corner has a sign. A plate a hundredth of a millimetre thick is closed. So are three rails that lie along no axis, of 96 m by 1.465 mm, 96 m by 23.4 mm in 256 pieces and 768 m by 46.9 mm in 4,096 pieces, whichever of their triangles comes first.
3. **Nearly closed is open.** These push to both sides, as before this requirement: a block without any one of its triangles; a block with any one triangle wound the other way; a block with a gap of a hundredth of a millimetre at one corner; a block that looks inward, alone or beside one that looks outward; a sheet with a front and a back; a sheet of four corners exactly in one plane whose two sides are split along opposite diagonals, whichever corner its triangles begin with.
4. **The wall stays solid.** The closed wall of [REQ-PHYS-047](REQ-PHYS-047.md) stops the 160 balls and the three boxes of the third criterion there.
5. **It carries.** 25 boxes, balls, capsules and cylinders fall onto a closed slab half a metre thick with an uneven top. After four seconds none of them is in the slab or under it.
6. **An open sheet has two sides.** A ball that comes at 10 m/s from above is stopped by a sheet of two triangles, and one that comes from below too.
7. **Nothing is held inside.** A ball inside a closed box whose faces look outward leaves it. In the same box with its faces looking inward it stays: that box is a room.
8. **Mirrored.** A block that a model places mirrored along one axis, or along all three, looks outward as before, with a list of indices and without one, alone and beside one that is not mirrored. So does one that is mirrored along two axes, which is a turn.

## Verification

- Criteria 1 and 4 to 7, and the wall with corners of its own in criterion 2: the tests `req_phys_049_*` in `crates/vibe-physics/tests/closed_meshes.rs`.
- Criteria 2 and 3: the tests `req_phys_049_*` in `crates/vibe-physics/src/closed.rs`.
- That the back of a triangle pushes on two sides alone: the test `req_phys_049_*` in `crates/vibe-physics/src/seams/tests.rs`.
- Criterion 8: the test `req_phys_049_*` in `crates/vibe-engine/src/model_colliders/geometry.rs`.

## Notes

Criterion 7 is a change for a closed box whose faces look outward and that is used as a room from the inside. Such a room needs its faces to look inward, or walls with a thickness.

A mesh with a hollow in it, as a hollow ball has, has a part that looks inward, and keeps two sides. That is the careful choice: a part that looks inward by mistake cannot be told from a hollow.

**A low leaning edge.** A body that slides sideways onto the edge of a mesh that leans back and is a few centimetres high is thrown up, and can tip over. That is older than this requirement and is not cured by it (#1754). With it the body tips over less often at an edge of 1, 2 and 8 cm, and **more often at one of 4 cm**: a car's shell leans over 45° in 129 of 330 starts, and in 91 before; over 80° in 92, and in 56 before.

**A file with both sides of every triangle.** Some programs write each triangle twice, once for each side. Of two triangles with the same corners the cooking keeps the first ([REQ-PHYS-025](REQ-PHYS-025.md)), so the order in the file decides which side such a closed box pushes to. A room has to be written with its inner side alone.

A box, a ball and a hull of the engine push only outward too: the triangles of a closed mesh now do the same.
