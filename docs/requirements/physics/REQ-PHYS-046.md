# REQ-PHYS-046: Ground from a grid of heights

| Field | Value |
|---|---|
| ID | REQ-PHYS-046 |
| Area | Physics |
| Priority | High |
| Status | Implemented |
| Source | Issue #1620 |
| Crates | `vibe-physics`, `vibe-engine`, `vibe-editor` |

## Requirement

A collider can be a grid of heights: posts at one spacing along x and z, a height for each post, and for each cell whether it has ground. A body rests on it and slides over it, a cast and a ray end on it, and a wheel of a vehicle and a character stand on it, at the heights that the posts give, also where two cells meet. A cell without ground lets a body, a cast and a ray pass. The collider is for a body that does not move.

## Rationale

A large ground is a grid of heights ([REQ-RND-161](../rendering/REQ-RND-161.md)), and what is drawn has to be what is stood on. As triangles made in code it cannot be used: a body hops at their edges (issue #1709). The library has a grid of heights with a correction for the edges between its cells, and a trial before the design showed what of it can be used (issue #1620, the comment of 2026-12-29):

- Contacts of bodies inside one grid are clean.
- The library's own cast onto its grid is not: of 115,200 casts onto a plane, 147 found no ground, 4,811 gave a normal more than half a degree wrong, and the worst ended 1.77 m from the plane. The engine's own search ([REQ-PHYS-018](REQ-PHYS-018.md), criterion 7), taking the triangles of the grid one by one, ended every one of them within 0.02 mm with the normal of the plane.
- Two grids that meet at a border are not clean for a body with flat sides: a box that crosses the border at an angle hops up to 147 mm. Letting the grids overlap is worse. So a ground is one grid, with cells cut out where it has none, and not one grid for each tile of its files.

## Acceptance criteria

1. `Collider::heights` makes a collider from a `HeightGrid`: the count of posts along x and z, the spacing in metres, the heights by rows (rows go to +z, and in a row the posts go to +x) and, if any, for each cell by rows whether it is a hole. The middle of the grid is at the place of the entity. On a grid that lies in the plane `y = 0.1 x - 0.3 z + 2`, a ray straight down at 400 places ends within 0.1 mm of the plane, and a ball cast straight down touches the plane within 0.1 mm with the normal of the plane.
2. A cast of a ball, a capsule, a box and a cylinder onto a grid that lies in a plane ends within 0.05 mm of the plane with the normal of the plane within 0.0001 of its cosine, and none finds no ground: with posts 0.25 m and 1 m apart, level and on a slope of 22 %, at 0, 30, 60 and 75 degrees from straight onto the plane, over ways of 0.1 m, 1 m and 10 m, aimed at a border of cells, at each diagonal of a cell, at a post, at any place, and at the border between two grids.
3. A box of 0.5 m without friction of its own slides at 10 m/s for two seconds over a level grid, in four directions (0, 17, 45 and 80 degrees from the rows) from four places, with posts 1 m and 0.25 m apart: it rises or falls less than 0.5 mm.
4. The kart of [REQ-PHYS-042](REQ-PHYS-042.md) coasts at 20 m/s over a level grid in three directions, with posts 1 m and 0.25 m apart: every wheel has ground in every step and touches it within 0.01 mm of its height, and the body rises or falls less than 1 mm.
5. A ball over a hole of four cells falls through it, a ball beside the hole rests on the ground, a ray through the hole finds nothing, and a ball cast down inside the hole next to its rim comes to rest on the edge of the cell beside it.
6. A grid with fewer than two posts along a side, with a spacing that is not above zero, with a count of heights or of holes that is not that of its posts, or with a height that is not a number, makes no collider: `Collider::heights` gives `None`.
7. A scene does not hold the heights. A `ColliderShape::Heights` that is read from a scene has none and makes no collider, as a shape of a model that is not cooked yet makes none; what made the collider makes it again.
8. A ball of 0.3 m cast onto a grid with posts 0.25 m apart, onto a face of 85 degrees between two levels, and onto the rim of a cell without ground in level ground and in such a face, ends within 0.05 mm of where it touches, with the normal of what it touches within 0.0001 of its cosine; no normal rises over the true one by more than 0.01. The casts go straight down, lean into the face and away from it, and run along the face into it at a small angle, from inside a cell, from its diagonal and from its border. A wheel therefore does not take a wall for ground (issue #1709).
9. A terrain ([REQ-RND-161](../rendering/REQ-RND-161.md)) has one collider for each spacing of its posts. Where a finer spacing has the ground, the collider of the wider one has holes, so that a ray from above finds the height of the fine posts between the wide ones; both lie at the heights that the folder holds, within 0.2 mm. The colliders go when the terrain goes, and a folder that cannot be read makes none.
10. The spacing of the collider is not a level of quality: it does not follow the settings of the project. A game can give the collider of a terrain every second or every fourth post of the finest spacing (`Terrain::collider_step`); a post that is left out then lies on the line between its neighbours, and with another step the colliders are made again.

## Verification

- Criteria 1, 3, 4, 6 and 7, and the bodies and the ray of criterion 5: the tests `req_phys_046_*` in `crates/vibe-physics/tests/heights.rs`. Criterion 7 through a scene file and into a world of physics: `req_phys_046_a_scene_holds_no_heights_and_what_it_holds_makes_no_collider` in `crates/vibe-engine/tests/scene_components.rs`.
- The rays of criteria 1, 5 and 9 on the posts and the lines of a grid: the tests `req_phys_046_*` in `crates/vibe-physics/tests/heights_rays.rs`. Straight down at every post of a grid of three tiles; on rough ground 2 km and 3 km from the origin of the world, on the posts and one step of a number beside them, within 0.02 mm of the height; on the rim of a cell without ground; and leaning, against the first of all triangles on the way of the ray, found in numbers of 64 bits.
- Criterion 2 and the cast of criterion 5: the tests `req_phys_046_*` in `crates/vibe-physics/src/cast/tests/heights.rs`, with a cast that keeps a distance to the ground over a way shorter than that distance and the depth of the shape.
- Criterion 8: the tests `req_phys_046_*` in `crates/vibe-physics/src/cast/tests/heights_faces.rs`, which compare every cast with the nearest point of all triangles of the grid, found in numbers of 64 bits, and ask in every direction that each cast which reaches ground ends on it. A ball that begins in the ground: `crates/vibe-physics/src/cast/tests/heights_starts.rs`, and on a mesh of the same triangles the tests `req_phys_018_*` in `tests/mesh_starts.rs` beside it; every other shape that begins in the ground, on both: `tests/shape_starts.rs`.
- Criteria 9 and 10: the tests `req_phys_046_*` in `crates/vibe-engine/tests/terrain_ground.rs`, with the ray at every post of a terrain, every second and every fourth post, a folder that nothing can be made of, and the world of physics asked by a ray after every update in which a terrain is named, named anew and gone. That no setting of the project reaches the collider is not tested: no code reads one there.

## Notes

Each cell is two triangles with their common edge from the post at +z to the post at +x; what draws the ground uses the same edge.

A ray onto a grid of heights is the engine's own, as the cast is. The library puts a ray into one cell by its own arithmetic and makes the corners of that cell again from the size of the grid: of 2,209 rays straight down at the posts of a level grid of 48 cells a side, 984 found no ground (the review of pull request 1730). The engine's ray takes the posts as whole numbers of cells in numbers of 64 bits, asks both cells at a line between two, and meets a triangle by a test that leaves no gap at a common edge. Every other shape is asked as the library asks it.

A shape that lies in several triangles of a grid when its cast begins meets each of them at the time 0. The cast gives the hit of the triangle that is nearest to the middle of the shape, by the nearest place of the triangle and not by the place of the hit: beside it the point of a triangle is on an edge, and the direction from there rises over the face (of 250 balls that began in a face 0.4472 high, 130 had a normal of 0.5 and more). Which triangle is first after the start, and what a cast against one triangle gives, are as before. A collider that is a mesh of triangles has the same rule ([REQ-PHYS-018](REQ-PHYS-018.md), Notes): the same 250 balls on a mesh of the same triangles gave the same 130 before it.

The wheel of a vehicle does not take its ground from that one hit. Its ball is cast against each triangle by itself, as on a mesh, and a triangle that is no ground for a wheel is passed ([REQ-PHYS-042](REQ-PHYS-042.md), criteria 14 and 19).

The physics of an update has the ground of a terrain that was named before that update, and no longer that of one that is gone: the terrains are read in the phase `Input`, before the steps of physics. Physics takes them at its next fixed step, as every other collider: an update so short that it has no step leaves the queries of the world with the ground from before it. A terrain that a system of the game names later in an update is read, stood on and drawn from the next.

The collider of one spacing is the rectangle around its tiles, and it is made only when that rectangle has no more than 2 to the power of 26 posts (8,192 a side); tiles that lie further apart make no collider for that spacing, with the reason in the log.

Not met, and stated: where two colliders of heights meet, a body with flat sides can hop when it crosses the border at an angle (27 of 64 runs at posts 1 m apart, up to 146 mm; a ball, a cast and a wheel are clean there). A ground with several spacings has such a border where a finer spacing ends against a coarser one (issue #1718).

The load of a wheel changes near a seam of triangles whatever the collider is made of (issue #1710); criterion 4 does not test the load.

Not tested: a body that moves with a grid of heights as its collider, a grid on an entity that is turned or scaled, and a ray that runs level over a grid.
