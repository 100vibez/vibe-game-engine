# REQ-ASSET-039: Gates along a road count the laps of what passes them in order

| Field | Value |
|---|---|
| ID | REQ-ASSET-039 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #1596; the tracker #1590 |
| Crates | `vibe-assets` |

## Requirement

`Gates` SHALL hold stations of a road in the order in which they are to be passed, and SHALL tell, from the station of a vehicle in each step, when the vehicle passed the gate that comes next and when it passed the last one, which ends a lap. A gate SHALL count only forwards, only when the caller says that the vehicle is inside the road, and only for a way that was driven.

## Rationale

A lap is "over every gate, in order, and then over the line". A game that checks this with thin boxes in the world misses a fast vehicle: at 86 m/s a car moves 1.4 m in a step, further than a box is thick. Two stations of one vehicle, a step apart, have the gate between them or not, at any speed.

Only the gate that comes next counts. So a driver who turns around, or who cuts across the middle of the track and leaves gates out, has not done a lap; and a vehicle that the game puts back on the road has not driven the way between.

## Acceptance criteria

The road is closed and 1000 m long, with gates at 250 m, at 600 m and at the start. A way of more than 5 m in a step does not count as driven.

1. A step from 249 m to 250.5 m passes the first gate; the steps before and after pass nothing.
2. A step that ends on a gate passes it, and the next step, which begins on it, does not pass it again. With the start as the only gate, a step from 999 m to 0 m ends lap 1.
3. Steps of 1.43 m (86 m/s) pass a gate without a step near it.
4. Passing the start first is nothing: the gate at 250 m comes next. After 250 m and 600 m, the start ends lap 1. A second lap that leaves the gate at 600 m out is no lap.
5. Backwards over a gate passes nothing. Forwards over it while the caller says that the vehicle is not inside the road passes nothing. A station that is 100 m further in one step passes nothing.
6. An open road ends its one lap at its last gate.

## Verification

The tests `req_asset_039_*` in `crates/vibe-assets/src/road/gates.rs`.

## Notes

Whether a vehicle is inside the road is the caller's rule, from `Road::place_of`: within the width, and near the surface (one build sheet says from 1 m under it to 5 m over it).

Not in this requirement: who is ahead of whom, and the way of a vehicle on a branch that leaves the road and comes back. They follow under issue #1596.
