# REQ-ASSET-038: The section of a road is swept along it into triangles to draw and to drive on

| Field | Value |
|---|---|
| ID | REQ-ASSET-038 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #1596; the trackers #1589 and #1590 |
| Crates | `vibe-assets` |

## Requirement

A `Section` SHALL describe a cut across a road as bands of points that are measured from the centre line or from an edge of the paved width, each band with a kind of surface, a material, and whether it is drawn and whether it collides. `Road::sweep` SHALL place the section at rows along the road, by its frame and its width ([REQ-ASSET-037](REQ-ASSET-037.md)), and join neighbouring rows by triangles: one mesh to draw for each material, and one mesh to collide with for each kind of surface. A closed road SHALL join its last row to its first one with the same corners. The ground SHALL be the same, to the last bit, on every machine.

## Rationale

A person at the wheel feels every step in the ground. A road made from one line has none: each row follows from the row before, the bank turns the whole row, and where the lap closes the last triangles end on the corners that the first ones began with, so a wheel that rolls over the start line meets nothing.

One mesh for each kind of surface for the whole road means that a wheel learns what it stands on from the collider that it meets, and that no cut runs across the road where two pieces would meet.

What is drawn and what collides are swept apart, with their own rows. A phone can draw rows two metres apart; the ground has the rows of the document on every machine, so the race is the same race. Folds of a cloth or the slots of a drain are drawn over a smooth ground: a band can be drawn only, or collide only.

## Acceptance criteria

The counts are those of a sweep without lanes (`SweepOptions::without_lanes`): two corners in a row for a band of two points. With the lanes that `Road::sweep` makes when nothing else is asked, a band has more corners between them ([REQ-ASSET-040](REQ-ASSET-040.md)).

1. A level road of 100 m by 8 m with a flat deck gives, at rows half a metre apart, a ground of 201 rows of two corners at x = ±4 and 400 triangles that all face up. Drawn at rows two metres apart it has 51 rows; each corner has a normal of length one, and the way across the band and the station, in metres, as its place on a picture.
2. A closed road has no row twice: with `n` rows its ground has `2n` corners and `2n` triangles, every line across the road is a side of two triangles, and only the `2n` lines along the two edges are a side of one. What is drawn has the first row again as its last one, with the length of the road as its station on a picture.
3. Where the keys give a bank of 15° and a width of 10 m, the two corners of the row are 10 m apart and the right one is 10 · sin 15° higher. At 30° and 12 m they are (10.39, 6) apart.
4. Bands go to the mesh of their material and to that of their kind of surface: two strips of grass of the same kind are one ground mesh. A band that is not drawn is in no drawn mesh, and one that does not collide is in no ground mesh.
5. A wall at the right edge whose points go from its foot to its top, and one at the left edge whose points go from its top to its foot, both face the road, in their triangles and in their normals.
6. Where a band bends by 45°, the normal at the bend is between those of its two sides, 22.5° from each, and the way across goes on along the slope.

## Verification

The tests `req_asset_038_*` in `crates/vibe-assets/src/road/sweep/tests.rs`.

## Notes

The rows are made a little closer than asked so that a whole number of them fits the road: 2,880 for 1,440 m at half a metre.

One section holds for the whole road. A section that changes along the road, and blends into the next, comes with the road that needs it (#1589).

A corner of what is drawn has no tangent: the engine derives it from the place on the picture.

Not in this requirement: branches that join the road in one surface, and rows that are further apart where the road is straight. They follow under issue #1596.
