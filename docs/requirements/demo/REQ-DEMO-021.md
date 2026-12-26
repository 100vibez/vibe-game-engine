# REQ-DEMO-021: A closed lid holds a walkable bronze shadow

| Field | Value |
|---|---|
| ID | REQ-DEMO-021 |
| Area | Demo |
| Priority | High |
| Status | Implemented |
| Source | Issue #1272, tracker #1270 |
| Crates | `hold-the-sun` |

## Requirement

Only the sun and a marked bronze caster SHALL create a walkable shadow on a receiving surface.

## Rationale

The player sees an incomplete shadow and can discover how to make it reach the far bank.

## Acceptance criteria

1. With the lid open, the footprint is the projection of the complete marked convex body on its scene receiver. A moving light cannot solidify it. Once the light is still for a moment the projected footprint supports the player.
2. Closing the lid keeps that footprint indefinitely, including while carrying the bowl. Opening it elsewhere releases the old shadow, preserving just the occupied footing until stepped off.
3. For a 1.2 m post and a light 1.5 m high, a light 1 m behind its far top edge reaches 4 m beyond that edge. At 1.5 m it reaches 6 m. Unmarked objects produce no solid path.

## Verification

The req_demo_021 tests check the crossing lengths, marked-only rule, settling, indefinite retention and occupied footing.
