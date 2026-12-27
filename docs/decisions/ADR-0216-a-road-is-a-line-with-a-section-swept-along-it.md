# ADR-0216: A road is a line with a section swept along it

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-27 |
| Serves | [REQ-ASSET-037](../requirements/assets/REQ-ASSET-037.md), [REQ-ASSET-038](../requirements/assets/REQ-ASSET-038.md), [REQ-ASSET-039](../requirements/assets/REQ-ASSET-039.md), issue #1596 |
| Rests on | — |

## Context

Two games need a road: a track of 1,440 m that closes on itself, with banks of up to 20°, widths from 9 m to 14 m and two cuts (#1590), and a valley road of 2.4 km (#1589). Their designer gives each as a table: a point of the middle of the road every few metres, with the bank and the width there. The same table is the source of everything that has to agree: the picture of the road, the ground that the wheels roll on, where a vehicle is along the lap, the gates, who is ahead, and where a driver without a person aims.

The engine had models that are read from files, and colliders of triangles. It had no curve.

A wheel of a vehicle is a ball that is cast down on triangles (issue #1595). A step of one millimetre between two triangles is felt at 22 m/s, and a gap is a hole.

## Options considered

1. **The road is modelled by hand in a modelling program**, as one mesh. The picture and the ground agree, and nothing else does: stations, gates and the width at a place would be measured from the mesh or written a second time. A change of one bend is a day of work, and the two machines cannot check that they hold the same road.
2. **The road is a line through points, with a section that the engine sweeps along it.** The table is the only source. The picture, the ground, the stations and the gates are computed from it.
3. **Pieces from a kit** (a straight, a bend of 30°, a ramp) that snap together. Quick to lay out, but the sheets ask for bends whose radius, bank and width change along them, and every joint between two pieces is a seam under a wheel.
4. **A height field** with the road painted on it. A bank of 20° over 9 m needs a fine grid over the whole map, a bridge over another road cannot be said, and the station of a point still needs a line.

## Decision

Option 2, in `crates/vibe-assets/src/road/`. It is data and arithmetic: no window, no renderer and no physics is needed to make a road or to ask it something.

- **The centre line** goes through the points of the table, by a curve of the third degree between each two that takes its direction at a point from the points before and after it (Catmull and Rom 1974, "A class of local interpolating splines"). It passes through every point, so the table can be checked against the road by eye, and moving one point changes four pieces and no more. A line is open or closed.
- **A station** is the way along the line from its start, in metres. The lengths are summed in 64 bits, with a rule of five points on each eighth of a piece. On a circle of 100 m through 48 points the length is 2.3 mm short over 628 m and the line is 0.7 mm from the circle.
- **Bank and width** are keys by station with straight lines between them. On a closed road the last key runs into the first.
- **The frame** at a station is the place of the middle of the road, the direction along it, the direction to the right, which is level before the bank and turned about the direction along the road by the bank, and up. A positive bank lifts the right edge.
- **The section** is a list of bands across the road: each from one point to the next, where a point is so many metres from the middle or from an edge and so many metres over the surface. A band has a material for the picture and a kind of surface for the ground, or only one of them: a deck, a strip beside it, a rail.
- **The sweep** puts the section at rows along the line and joins the rows by triangles. The rows of the picture and those of the ground have their own spacing. A closed road ends on the points of its first row, not on a copy of them: there is no seam.
- **The place of a point** on the road is its station, how far it is to the right of the middle and how far over the surface. With the station of the step before as a hint it is a search of a few pieces, not of the line.
- **Gates** are stations. A vehicle passes a gate when its station crosses it forwards ([REQ-ASSET-039](../requirements/assets/REQ-ASSET-039.md)).

The sines and cosines of the bank are computed by the crate's own series, with plus, minus, times and divide only, so that two machines sweep the same triangles to the bit. Why that matters, and what else it needs, is the subject of issue #1597.

A road is not a new kind of thing to draw or to collide with. A swept road is put into the store of models under a name, and is then drawn and collided with as a model that was read from a file.

## Consequences

- One table makes the picture, the ground, the stations and the gates. They cannot disagree.
- A road is made when a level starts: a lap of 1,440 m is about 30,000 triangles of ground at rows of 0.5 m. The time this takes is to be measured on the lowest hardware level (#1585), where the picture can have fewer rows than the ground; the ground is the same on every level, so that a lap is the same lap.
- The line is not a circle in a bend that the designer drew as one: it is within a millimetre of it when the points are 13 m apart at a radius of 100 m, and further when they are fewer. The tables of both games have a point every 2 m.
- The right of the frame is level before the bank. A road that goes straight up, as in a loop, has no such direction: this decision does not carry a loop.
- Not decided here: a branch that leaves a road and comes back, with the weld of the two grounds where they meet; the order of the vehicles in a race; a file format of the engine's own for a road, and its editing in the editor. A game reads its table with a few lines of its own until then.
