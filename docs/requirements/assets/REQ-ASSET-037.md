# REQ-ASSET-037: A road has a centre line through points, with stations, a bank and a width

| Field | Value |
|---|---|
| ID | REQ-ASSET-037 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #1596; the trackers #1589 and #1590 |
| Crates | `vibe-assets` |

## Requirement

`CentreLine` SHALL be a smooth line through given points, open or closed, on which a station is the length along the line in 3D, and SHALL give the place and the direction at a station and the station nearest to a point. `Road` SHALL add a bank and a width that are given at some stations and go on a straight line between them, and SHALL give the frame of the road at a station (forward, right along its surface, up out of it) and where a point of the world is on the road: its station, its distance to the right of the centre and its height over the surface. The same points and numbers SHALL give the same road, to the last bit, on every machine.

## Rationale

A road is drawn by a person as a line on a map with a few numbers along it: how wide, how much it leans in a bend. Everything a game needs comes from that line: the surface to drive on, where the start is, how far a kart has come and who is ahead. A station is the one number for "where on the road", and a metre of station is a metre driven on the centre line, so "the gate at 160 m" means the same to the designer, to the track and to the lap clock.

The length of such a curve has no formula. It is summed once into a table in 64 bits.

The frame is level across before the bank is applied. A frame that carries its twist along the line would let the bank of a long road drift from what its designer wrote.

The same road on every machine matters because two machines that race each other, or one that plays back what another recorded, have to agree on where the road is. So the bank is turned with a sine made of sums and products, not with that of the library of the machine (issue #1597).

## Acceptance criteria

1. A line through points on a straight line of 100 m has a length of 100 m to a nanometre, is at `s` metres from its start at station `s`, and points along the line everywhere. Stations before the start and after the end of an open line give its ends.
2. A line goes through each of its points, at the station that `station_of_point` gives, to a nanometre.
3. A station is the length along the line: on a line that bends and climbs, the way summed in pieces of a millimetre up to station 120 is 120 m to a micrometre.
4. The direction does not jump at a point: a micrometre before it and a micrometre after it the directions differ by less than a millionth.
5. A closed line through 48 points of a circle of 100 m is 2π · 100 m long ± 0.05 m, starts at its first point, gives the same place and direction a whole length further and a whole length back, stays within 0.01 m of the circle, and its direction does not jump at the start. A closed line that repeats its first point as its last one is the same line.
6. `scaled_to` makes a line of the length asked for, to a nanometre, about its first point, which stays.
7. Points that make no line are refused with the reason: fewer than two, or three for a closed line; a coordinate that is not a number; two points in a row at one place.
8. `Keys` gives the value on the straight line between two keys; before the first and after the last key the value of that key on an open road, and on a closed road the line from the last key around the start to the first one.
9. On a road that goes along -Z up a slope of 10%, right is +X, level, and up is across both. A bank of 30° turns right up by half its length, and right, up and forward stay across each other.
10. A point 3 m to the right of the centre and 0.5 m over the surface of a banked closed road has its station to a micrometre, 3 m ± a micrometre as its distance to the right and 0.5 m ± a micrometre as its height, with and without a station that it is known to be near.
11. Where a road passes over itself, a point between the two decks has the station of the nearer deck without a hint, and with the station of the other deck as a hint it has a station on that deck.

## Verification

The tests `req_asset_037_*` in `crates/vibe-assets/src/road/tests.rs` and `crates/vibe-assets/src/road/keys.rs`. The sine and the cosine are compared with those of the machine in `crates/vibe-assets/src/road/exact.rs`.

## Notes

The curve is the uniform Catmull-Rom curve (Catmull and Rom 1974, "A class of local interpolating splines", in Computer Aided Geometric Design). It can overshoot where its points are spaced very unevenly (Yuksel, Schaefer and Keyser 2011, "Parameterization and applications of Catmull-Rom curves", Computer-Aided Design); a designer who gives points 40 to 80 m apart does not meet that, and one who gives a table of samples half a metre apart gets the table.

An open line goes on past each end as it came: the point before the first one mirrors the second.

The axes are those of the engine: Y up, and a road that goes along -Z has +X to its right. A table that was written for a map with +Z up the page and +X to the right is mirrored when it is read as it is; the tool that reads it turns the sign of Z.

Not in this requirement: the section of the road and its meshes, branches, gates and laps, and the file that a person writes. They follow under issue #1596.
