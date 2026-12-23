# REQ-DEMO-020: The player carries the sun in a pierced bowl

| Field | Value |
|---|---|
| ID | REQ-DEMO-020 |
| Area | Demo |
| Priority | High |
| Status | Proposed |
| Source | Issue #1272, tracker #1270 |
| Crates | `hold-the-sun` |

## Requirement

The player SHALL open, close, take, place and deliberately move the bowl.

## Rationale

A small world-space light lets the player discover a relation between distance and shadow length. Looking around must be safe.

## Acceptance criteria

1. The closed bowl contains a 0.5 mm diameter ember. Opening the lid grows the sun continuously to 5 cm in diameter. Size, brightness and the position between the two light sockets interpolate along the measured lid-angle curve. Closing reverses that travel.
2. At the crossing, the pedestal and the player's grip both place the open sun 1.5 m above the floor. At the overlook the hand lifts so that the carried sun stays in view as the great bowl wakes. Stepping back or deliberately changing reach moves the light horizontally. Looking around at rest leaves it still. On walking, it eases in front of the body in the new facing direction. Pickup and changes of reach do not snap the bowl.
3. A placed bowl stays on its pedestal while the player moves. The open lid leaves a clear line from the eye to the carried sun, including during pickup and placement. While walking, the hinge turns to the nearer lateral side. At the overlook the lid opens to the right of the sun, clear of the machine. Taking the bowl preserves its bearing on the seat, and setting it down preserves its carried bearing throughout the arc. Looking around at rest leaves the bowl still. A fall at the first crossing returns the player to the near bank with the bowl on its pedestal within one second.

## Verification

The req_demo_020 tests cover reversible growth, pickup, reach, height, placement and recovery. The walkthrough also turns the camera and falls.
