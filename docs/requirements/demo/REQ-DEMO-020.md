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
2. On level ground both the pedestal and carried sun put its centre 1.5 m above the floor. Stepping back or deliberately changing reach moves the light horizontally. Looking around at rest leaves it still. On walking, it eases in front of the body in the new facing direction. Pickup and changes of reach do not snap the bowl.
3. A placed bowl stays on its pedestal while the player moves. Carrying and placing the bowl turn its hinge beside the line of sight to the sun. Looking around at rest leaves the bowl still. A fall at the first crossing returns the player to the near bank with the bowl on its pedestal within one second.

## Verification

The req_demo_020 tests cover reversible growth, pickup, reach, height, placement and recovery. The walkthrough also turns the camera and falls.
