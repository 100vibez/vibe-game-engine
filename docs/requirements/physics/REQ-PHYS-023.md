# REQ-PHYS-023: A character pushes the dynamic bodies that it walks into

| Field | Value |
|---|---|
| ID | REQ-PHYS-023 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #563; the boxes of the puzzles of `devlog/roadmap/demo-game.md`; [ADR-0025](../../decisions/ADR-0025-character-controller.md) |
| Crates | `vibe-physics` |

## Requirement

A character that walks into a dynamic body SHALL push it by the momentum of `CharacterController::mass` at the velocity that the character wants, shared with the mass of the body.

## Rationale

The player of the demo pushes boxes onto plates. A kinematic character keeps a gap to what it touches, so the simulation alone never pushes a body. Two of the three engines that were looked at leave the push to the game; the third pushes with the mass of the character, 100 kg by default, which is the default here.

Rapier's `solve_character_collision_impulses` gives a box half the speed of the character (ADR-0025, finding 2), so the engine computes the impulse from the wanted velocity.

## Acceptance criteria

The test character of REQ-PHYS-020 walks at 2 m/s for two seconds towards a dynamic box with sides of 1 m on the floor. It reaches the box after 0.68 m.

1. A box of density 1 (1 kg) moves at least 90 % of the 3.32 m that the character walks after it reaches the box, and stays in front of the character.
2. A box of density 1000 moves less than 60 % as far as the box of density 1.
3. A character with a `mass` of 0 does not move the box (less than 1 cm) and stops at its skin to the box, within 1 cm.

## Verification

Tests named `req_phys_023_*` in `crates/vibe-physics/tests/character_push.rs`.

## Notes

A box is pushed once in a step, at the point of contact, so a push above or below its centre also turns it. The character has no limit of force.
