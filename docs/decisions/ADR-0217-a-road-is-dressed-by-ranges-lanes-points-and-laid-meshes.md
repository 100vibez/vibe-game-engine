# ADR-0217: A road is dressed by ranges of a picture, lanes, points along an edge and laid meshes

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-28 |
| Serves | [REQ-ASSET-040](../requirements/assets/REQ-ASSET-040.md), REQ-ASSET-041, issue #1611 |
| Rests on | [ADR-0216](ADR-0216-a-road-is-a-line-with-a-section-swept-along-it.md) |

## Context

A road made from a line ([ADR-0216](ADR-0216-a-road-is-a-line-with-a-section-swept-along-it.md)) is a grey deck with walls. The track of the kart game needs more of the same road: a deck with a printed pattern that meets itself at the start line, rails with posts every 2 m of their own edge, a gantry over the line, and marks of paint that lie on a deck that leans and bends.

The first program that drove on a swept road also found a fault of the sweep. A quad between two rows is two triangles, and where the road changes its lean, or climbs in a bend, the two do not lie in one plane. On a deck of one piece across, a wheel felt the fold twice in every row. The program cut its deck into lanes of a metre, and the fold became fourteen times smaller.

## Options considered

For the lanes:

1. **Each program cuts its own deck**, by giving the band a point every metre. It works, and every program has to know that it must.
2. **The sweep cuts, when asked.** The triangles of a straight road stay few. A program that does not ask has the fault and is not told.
3. **The sweep cuts, unless told not to.** A straight road pays for triangles that it does not need, until its program says so.

For what stands and lies on a road:

1. **Bend every model along the road.** One function for everything. A post of a rail or a box of 2 m then shears in a tight bend.
2. **Place rigid things at points of the road, and lay flat things on it.** Two functions, and a rule which is for what.

## Decision

**Lanes are on by default** (option 3): `Road::sweep` cuts every stretch of a band into lanes of a metre or less, and `SweepOptions::without_lanes` switches them off. The fault that lanes prevent is silent and every road with a bend has it, so the safe form is the default and the saving in triangles is the choice. The maintainer decided this on 27 December 2026.

This changes what a caller of `Road::sweep` gets: the same surface, in more triangles. A deck of 8 m with rows half a metre apart has 3,200 triangles of ground in 100 m, and had 400. The kart program drops its own cutting and gets 14 lanes where it had 12, because the sweep makes equal lanes for the widest row.

**The picture.** A band may have a part of a picture across it, from its first point to its last (`Band::textured`). Along the road a picture repeats every `SweepOptions::picture_length` metres. On a closed road the sweep says by how much of a repeat the picture does not meet itself at the start line, and does not stretch it silently; `Road::picture_length_near` gives a length that fits.

**Rigid things are placed, flat things are laid** (option 2). A post, a pile or a gantry is a model that is placed, unbent, at a point along an edge of the road. A mark of paint, or a thin part that has to follow the edge, is a mesh whose every corner goes through the road at its own station, and whose triangles are cut where the ground under it has its rows and lanes, so that it lies as far over every facet as it was made to. Both come with REQ-ASSET-041.

**No component remembers that a mesh is laid on a road.** To lay a mesh is a function that gives a new mesh. The editor has no work on roads, and nothing needs to move a mark along a road after it was made. The maintainer decided this with the lanes.

## Consequences

- A program that swept a straight, level road gets eight or more times the triangles of its deck, for nothing, until it says `without_lanes`.
- The ground and what is drawn have the same lanes. A machine that draws fewer rows still drives on the same ground.
- A band keeps its own points. Lanes are equal parts of each stretch between two points, so their width changes a little with the width of the road.
- A picture across a band is stretched where the band gets wider. A band that should show more of the picture where it is wider keeps the picture in metres.
- Not there: joining two roads into one welded surface, as where a cut leaves the main line and comes back. That is a design of its own.
