# REQ-ASSET-040: A swept road has lanes, and a picture has its place across and along it

| Field | Value |
|---|---|
| ID | REQ-ASSET-040 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #1611; the trackers #1589 and #1590 |
| Crates | `vibe-assets` |

## Requirement

`Road::sweep` SHALL cut each stretch of a band between two of its points into lanes no wider than a metre, as many in every row, in the ground and in what is drawn. `Road::sweep_with` SHALL take the width of a lane, or no lanes, from `SweepOptions`. A band SHALL be able to have a part of a picture across it (`Band::textured`), and a picture SHALL repeat along the road every `SweepOptions::picture_length` metres. On a closed road the sweep SHALL say by how much of a repeat the picture does not meet itself at the start line, and `Road::picture_length_near` SHALL give a length that fits the road a whole number of times.

## Rationale

**Lanes.** A quad between two rows is two triangles. It is flat only where the road is straight and leans the same at both rows. Where the lean changes, or where the road climbs in a bend, the two triangles make a fold. On a deck of 12 m whose lean changes by 20° in 100 m the fold is 5 mm high in the middle of every quad, and a wheel that drives over it feels a change of slope twice in every row: the kart of 190 kg had 200 N more and less on its dampers 44 times a second, until its program cut the deck into lanes. The fault is silent, and every road with a bend has it, so the lanes are there unless a program switches them off.

**The picture.** A deck with a printed pattern, a rail with a stripe and a kerb share one picture, each with its own part of it, and the part must stay on the band where the road gets wider. Along the road a pattern repeats every so many metres, and on a lap it has to meet itself at the start line.

## Acceptance criteria

The road of criteria 1, 2, 5 and 6 is level, 100 m long and 8 m wide, with a flat deck from edge to edge.

1. `Road::sweep` with ground rows half a metre apart gives a ground of 201 rows of 9 corners, a metre apart from x = -4 to x = 4, and 3,200 triangles. What is drawn has the same 9 corners in each of its rows.
2. `SweepOptions::without_lanes` gives 2 corners in a row, `with_lanes(3.0)` gives 4 and `with_lanes(0.5)` gives 17. A stretch that is narrower than a lane is one lane.
3. On a road of 12 m whose lean goes from 0° to 20° in 100 m, with rows half a metre apart, the ground without lanes is 5.2 mm ± 0.3 from the smooth road in the middle of its worst quad. With lanes of a metre it is less than 0.5 mm. The corners at the two edges are the same with and without lanes.
4. Where the width goes from 8 m to 11.5 m there are 12 lanes in every row, of the ground and of what is drawn: 0.667 m wide in the first row and 0.958 m in the last.
5. A band with `textured(0.25, 0.75)`, on a road that gets wider from 8 m to 12 m, has 0.25 at its first corner and 0.75 at its last one in every row, and its corners between them by their way across. A band without it has its way across in metres.
6. With `with_picture_every(10.0)` the row at 56 m has 5.6 as its place along the picture. Without it the place is the station in metres.
7. On a closed road of about 628 m, `picture_length_near(10.0)` is the length of the road divided by 63. With it the sweep gives `picture_break` 0 and the last row has 63 as its place along the picture. With 10 m itself `picture_break` is the part of a repeat that is missing, more than 0.01.

## Verification

The tests `req_asset_040_*` in `crates/vibe-assets/src/road/sweep/tests/lanes.rs`.

## Notes

The lanes of a stretch are as many as keep a lane no wider than asked in the row where the stretch is widest, of the rows of the ground and of what is drawn together. Both meshes have the same lanes.

Lanes multiply the triangles of a band by their number: the deck of criterion 1 has 3,200 triangles of ground and not 400. About as wide as the rows of the ground are long is enough; narrower lanes gain little.

A band keeps its own points where they are. A point that a band has in its middle, as the top of a crown, stays a corner, and the lanes are cut on each side of it.

This changes what `Road::sweep` gave before: [REQ-ASSET-038](REQ-ASSET-038.md) counts the corners of a sweep without lanes.
