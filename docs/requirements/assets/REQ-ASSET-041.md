# REQ-ASSET-041: Things are placed along an edge of a road, and a flat mesh is laid on it

| Field | Value |
|---|---|
| ID | REQ-ASSET-041 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #1611; the trackers #1589 and #1590 |
| Crates | `vibe-assets` |

## Requirement

`Road::along_edge` SHALL give points along the line that a point of a section draws along a road, the same way apart along that line, with the road at each point: forward along the line. On a closed road the spacing SHALL be fitted so that the points go once around and the last one is as far from the first as every point is from the next. `RoadFrame::upright` SHALL give a frame at the same place with the up of the world, and `RoadFrame::turn` the turn that brings the axes of the engine onto a frame. `Road::along_edge_between` SHALL give such points between two stations, with a point at each of them and the spacing fitted to the stretch; on a closed road the stretch MAY go through the start.

`Road::lay` SHALL lay a mesh on a band of a road: every corner of the mesh goes to its own place along and across the road, and the triangles of the mesh SHALL be cut where the band has its rows, its lanes and the line across each of its quads, so that every piece lies on one facet of what is drawn. `Road::lay_on_ground` SHALL do the same on the rows of the ground, and `Road::lay_at` SHALL lay a mesh whose origin is a point of the section and not the centre line.

## Rationale

**Along an edge.** The posts of a rail stand every 2 m of the rail. On the outside of a bend the rail is longer than the middle of the road and on the inside shorter: around a ring of 100 m, a rail at 107 m has 336 posts and one at 93 m has 292, where stations of the middle line would give both 314 and leave the posts 2.14 m and 1.86 m apart. On a lap the last bay has to be as long as the others, or a short bay shows at the start line.

**Laid.** A mark of paint lies 4 mm over the road. Its triangles are flat, and the road is not: a mark of 4 m over a crest with a radius of 100 m, put down by its corners alone, is 16 mm under the road in its middle. Cut where the road has its facets, it is 4 mm over every one of them. The same holds across the road where the lean changes.

A thing with a body is placed and not laid: laid, a box of 2 m on a bend of 15 m would shear.

## Acceptance criteria

1. Beside a straight road of 100 m, 0.85 m outside the right edge, from 10 m on and 2 m apart: 46 points, each at its station and 4.85 m to the right, with forward, right and up as the road has them.
2. Around a level ring of 100 m with a road of 12 m, a metre outside each edge and 2 m apart: 336 points outside and 292 inside. Every point is as far from the next as the last from the first, to 0.5 mm, and the spacing was changed by less than a centimetre. Outside, 2 m of the line are 1.87 m of the road.
3. On a closed road, points asked for from 1.2 m before the start line begin there, and their stations go once around.
4. Where a road gets wider by 4 m in 100 m, the points at its right edge are 2 m apart along the edge, and their forward is along the edge, not along the road.
5. On a road that climbs 1 in 5 and leans by 30°, `upright` keeps the place and gives the up of the world with forward level; `turn` brings +X, +Y and -Z onto right, up and forward.
6. A plate laid on a straight, level road is moved along it and nothing else: its corners keep their height and their places on the picture, its triangles face up, and its area is the same, in more triangles.
7. A plate of 1 m by 4 m, 4 mm over the road, laid over a crest with a radius of 100 m on a road that is drawn in rows 2 m apart, is between 3.95 mm and 4.05 mm over what is drawn at every corner and in the middle of every triangle. The same plate with only its four corners put in their places is more than 10 mm under what is drawn in its middle.
8. On a road of 12 to 14 m whose lean goes from 0° to 20° in 100 m, a plate across three lanes is between 3.95 mm and 4.05 mm over what is drawn, and laid on the ground it is as much over the ground, in more triangles. Its normals lean with the road.
9. A plate from half a metre before the start line of a closed road to half a metre after it is one mesh around the start point, and is the same mesh when it is asked for by a station one lap further on.
10. What reaches beyond the band, to the side or past the end of an open road, is laid on the last facets carried on, with its area kept. A band with fewer than two points gives an empty mesh.
11. On a road that gets wider from 8 m to 12 m in 100 m, a strip of 2 m that is laid from the point 0.85 m outside the right edge and 0.5 m up has every corner 0.85 m outside the edge at the corner's own station, and 0.5 m over the road.
12. Between two stations, `along_edge_between` gives a point at each of them and fits the spacing: beside a straight road from 10 m to 30 m and 2 m apart, 11 points; to 31 m, 11 points 2.1 m apart. Around a ring from 1.2 m after its start to 1.2 m before it, the points are the same way apart to 0.5 mm, within a centimetre of what was asked, and none is on the start; the stretch over the start, asked for from the one to the other, has those two points as its ends.

## Verification

- Criteria 1 to 5 and 12: the tests `req_asset_041_*` in `crates/vibe-assets/src/road/edge/tests.rs`.
- Criteria 6 to 11: the tests `req_asset_041_*` in `crates/vibe-assets/src/road/sweep/tests/lay.rs`.

## Notes

A mesh to lay is read as it would lie on a straight, level road that goes along -Z from the origin: `x` is metres to the right of the centre line, `y` metres over the band and `-z` metres along the road. A model that has its front along +Z is turned by half a turn about Y first, as every model of that kind.

The band has to go from left to right, as a deck does. Give `lay` the band and the options that the road was swept with: they say where the rows and lanes are. A machine that draws the road in fewer rows lays its marks with the same options, and they lie on what that machine draws.

The length of a line beside a road is measured in pieces of 0.1 m of the road.

No component remembers that a mesh was laid on a road ([ADR-0217](../../decisions/ADR-0217-a-road-is-dressed-by-ranges-lanes-points-and-laid-meshes.md)).
