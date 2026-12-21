# REQ-PHYS-022: A character falls, lands, follows the ground and jumps

| Field | Value |
|---|---|
| ID | REQ-PHYS-022 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #563; [ADR-0025](../../decisions/ADR-0025-character-controller.md) |
| Crates | `vibe-physics` |

## Requirement

A character SHALL fall with the gravity of `PhysicsConfig` times `CharacterController::gravity_scale` while nothing holds it, SHALL stop on walkable ground and report it in `CharacterState::grounded`, SHALL follow the ground down by up to `snap_to_ground` while it stands on it, and SHALL jump to `jump_height` when the game asks for a jump while it is grounded.

## Rationale

The controller owns the vertical motion, so that a game sets a walking velocity and a jump and writes no system in the fixed step (ADR-0025). The jump is given as a height, so that it does not change with the gravity scale. The default jumps of two engines that were looked at are 0.90 m and 1.03 m; the default here is 1.0 m.

## Acceptance criteria

The test character of REQ-PHYS-020.

1. A character 5 m over the floor falls ½ g t² in 0.5 s, within 1 %, with g = 9.81 m/s². It is not grounded, and its `vertical_speed` is −4.905 m/s within 0.01 m/s.
2. With a gravity of 5 m/s² in `PhysicsConfig` and a `gravity_scale` of 2, it falls ½ · 10 m/s² · t², within 1 %.
3. A character that falls 2 m lands, is never lower than where it stands, and then stands on the floor within 1 cm, grounded, not sliding, with a `vertical_speed` of zero and the floor in `ground`.
4. A character that stands is grounded on the entity under it, does not move, and its `velocity` is zero.
5. With a `jump_height` of 0.5, 1.0 and 1.5 m, the highest place of the character after a jump is that much over where it stood, within 1 %. It then lands again and is grounded, and `CharacterMotion::jump` is `false` after the step that used it.
6. A jump asked for while the character falls does not change its fall, and `jump` is set back to `false`.
7. A ceiling 0.5 m over the head stops a jump: the character rises between 0.45 and 0.5 m and is back on the floor within one second.
8. Walking down a ramp of 30° at 8 m/s, a character with a `snap_to_ground` of 0.3 m is grounded in every step; with 0 it is not.
9. A character that walks off a ledge 2 m high falls, is not grounded on the way down, and lands on the floor below.
10. While `PhysicsConfig::paused` is set, the character does not move.

## Verification

Tests named `req_phys_022_*` in `crates/vibe-physics/tests/character_fall.rs`.

## Notes

[REQ-PHYS-033](REQ-PHYS-033.md) applies on a translating 3D platform. Criterion 4 above tests standing on a fixed floor. A rider with zero walk follows the deck while grounded. A jump leaves before carry and takes no velocity from the deck.

The fall follows the exact path under constant gravity in each step, so the top of a jump does not depend on the length of the step.

Ground counts as walkable by the normal of its surface under the character, read by a short ray, and not by the normal of the contact: on the edge of a step that normal points to the round bottom of the capsule.
