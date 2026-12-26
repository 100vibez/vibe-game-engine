# REQ-PHYS-030: A character walks, climbs, falls and jumps in 2D as in 3D

| Field | Value |
|---|---|
| ID | REQ-PHYS-030 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #848; decision 6 of ADR-0014; [ADR-0113](../../decisions/ADR-0113-a-character-and-one-way-colliders-in-2d.md) |
| Crates | `vibe-physics`, `vibe-physics-2d` |

## Requirement

`vibe-physics-2d` SHALL have the character controller of `vibe-physics` (`CharacterController`, `CharacterMotion`, `CharacterState`, `move_characters`), with 2D values, and a character in 2D SHALL walk, climb steps and slopes, fall, land, follow the ground, jump and push bodies by the rules of REQ-PHYS-020 to REQ-PHYS-023.

## Rationale

The 2D build had no character controller (ADR-0025). `examples/platformer` moves a dynamic box with its rotation locked, sets its speeds itself and decides that it stands with a cast of its own. A dynamic body slides on slopes and catches on steps; the controller of 3D sweeps a kinematic shape and has rules for these, tested. ADR-0113 builds the same code for 2D.

## Acceptance criteria

The test character is the capsule of REQ-PHYS-020, 1.8 m tall with a radius of 0.3 m, with the default settings, in steps of 1/60 s, under a gravity of 9.81 m/s².

1. Walking: criteria 1 to 3 of REQ-PHYS-020 hold in 2D: 4 m in a second at 4 m/s with the height steady and `velocity` (4, 0); the part along Y of `walk` is not used; a wall stops the character at its skin.
2. Steps: criteria 1 to 3 of REQ-PHYS-021 hold in 2D: steps of 0.1, 0.2 and 0.28 m are climbed, of 0.32 and 0.5 m are not, and ten stairs of 0.18 m are climbed and gone down, grounded in every step down.
3. Slopes: criteria 4 to 7 of REQ-PHYS-021 hold in 2D: ramps of 20° and 40° are walked up, of 50° and 60° are not; the character stands on 30° and slides down 60°.
4. Falling and jumping: criteria 1, 3, 4, 5, 7, 8 and 9 of REQ-PHYS-022 hold in 2D: the fall in half a second, the landing with the floor in `ground` and a `velocity` of zero, the jump heights of 0.5, 1.0 and 1.5 m with the request used up, the ceiling, the snap down a ramp of 30° at 8 m/s, and the walk off a ledge. Of criterion 4, what 2D has: a character that stands has the same place in every step and rests at its skin within the band, with a capsule, a box and a circle as its shape, on a box, on a floor of 100 m, on a floor at a height of 200 m and on an outline of segments.
5. Pushing: criteria 1 and 3 of REQ-PHYS-023 hold in 2D: a box of 1 kg is pushed at least 90 % of the way, and a character with a `mass` of 0 does not move it and stops at its skin.
6. A box character of 0.625 × 0.875, the size of the character of `examples/platformer`, walks at 6 units a second over a floor of three `Segments` pieces that meet, by 0.1 in every step, at the same height within 1 mm, and is grounded.
7. The tests of the 3D controller (REQ-PHYS-020 to REQ-PHYS-024) pass unchanged with the shared code.

## Verification

Tests named `req_phys_030_*` in `crates/vibe-physics-2d/src/tests/character/`, tests of the library of the 2D crate: `walk.rs` for criteria 1, 2, 3, 5 and 6, `fall.rs` for criterion 4, and `still.rs` for a character that stands (the last sentence of criterion 4), with one test for each ground, and `measured.rs` for one that is deep in the ground, lies on its side or stands at a rim. Criterion 7: the tests `req_phys_020_*` to `req_phys_024_*` of `vibe-physics` and `vibe-engine`.

## Notes

The defaults of `CharacterController` are in metres. A game whose units are tiles of 1 sets the step height, the snap, the skin and the jump height to its scale.

Platform carry ([REQ-PHYS-033](REQ-PHYS-033.md)) applies only in 3D. In 2D the rider stays put when the deck moves sideways (`req_phys_030_a_stationary_rider_does_not_gain_3d_carry`). Acceleration and control in the air belong to the game (ADR-0113).

**In a game (issue #902).** `examples/platformer` moves its character, a box of 0.625 × 0.875, with the controller: a step height and a snap of 0.25, a skin of 0.01 and a jump of 2.4 tiles, under a gravity of 30. Its tests in `examples/platformer/tests/play/moves.rs` show the landing, the jump onto a platform, the pit and the planks; a scene file names the controller `CharacterController2d` (REQ-PHYS-007).
