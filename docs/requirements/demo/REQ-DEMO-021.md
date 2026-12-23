# REQ-DEMO-021: A closed lid holds a walkable bronze shadow

| Field | Value |
|---|---|
| ID | REQ-DEMO-021 |
| Area | Demo |
| Priority | High |
| Status | Proposed |
| Source | Issue #1272, tracker #1270 |
| Crates | `hold-the-sun` |

## Requirement

Only the sun and a marked bronze caster SHALL create a walkable shadow on a receiving surface.

## Rationale

The outline shows whether the footprint reaches a landing. Its firmness tells the player when it will hold.

## Acceptance criteria

1. With the lid open, the footprint is the projection of the complete marked convex body on its scene receiver. For a round column the walkable hull uses 24 sides inscribed in the visible column. In the hand the open footprint is a preview and never bears weight. A resting open bowl can support the footprint after settling.
2. The instant the lid begins closing, the visible footprint becomes solid, even while moving. It holds indefinitely while carried or resting. Opening the carried bowl releases the path except where the player stands on it. That stationary patch extends at most 0.60 m from the feet, clipped to the old path. It holds until stepped off. Closing again on the patch cannot restore the path.
3. For a 1.2 m post and a light 1.5 m high, a light 1 m behind its far top edge reaches 4 m beyond that edge. At 1.5 m it reaches 6 m. Unmarked objects produce no solid path.

## Verification

The req_demo_021 tests check the crossing lengths, marked-only rule, pedestal settling, immediate capture, indefinite retention and retention of the occupied patch.
