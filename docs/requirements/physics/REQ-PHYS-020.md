# REQ-PHYS-020: A character walks at the wanted velocity and slides along what stops it

| Field | Value |
|---|---|
| ID | REQ-PHYS-020 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #563; item G3 of `devlog/roadmap/demo-game.md`; [ADR-0025](../../decisions/ADR-0025-character-controller.md) |
| Crates | `vibe-physics` |

## Requirement

An entity with `CharacterController`, a body that is kinematic by position and a collider SHALL move in each fixed step by the velocity of its `CharacterMotion::walk` along the ground, and SHALL slide along the colliders in its way, keeping its skin to them.

## Rationale

The player of the demo game walks through its levels. Rapier's `KinematicCharacterController` slides a shape through the world, but it is a call: each game would write the same system around it. The decision record gives the reasons for a component and a system in the fixed step.

## Acceptance criteria

The test character is a capsule 1.8 m tall with a radius of 0.3 m, with the default settings, on a static floor, in steps of 1/60 s.

1. A character that walks at 4 m/s along X for one second moves 4 m, within 1 %, and its height changes by less than 1 cm in each step. `CharacterState::velocity` is (4, 0, 0) within 0.01 m/s.
2. The part along Y of `walk` does not move the character: with `walk` (0, 5, 0) it stays where it is, within 1 cm.
3. A character that walks into a wall stops with its skin (0.02 m) to it, within 1 cm, and is never closer than that in any step.
4. A character that walks at (3, 0, 3) m/s into a wall across X goes on along Z at 3 m/s, within 5 %, after it touches the wall.
5. A walking character is drawn between two steps (ADR-0022): `StepPoses::drawn` at half of the way into the next step is the place halfway between the last two, within 0.1 mm.
6. A character passes through a sensor without a body, and the sensor sends one `CollisionStarted` with the character.
7. A character without `CharacterMotion` or `CharacterState` is given both after its first step, the motion with its default.
8. A `CharacterController` on an entity whose body is not kinematic by position, or that has no collider, moves nothing and gets no `CharacterState`.
9. At a wall of 6 to 100 m and on a floor of 1 km, of a box and of a mesh of two triangles, no cast of the controller misses, and none lets the character go more than 1 mm too far. That holds for moves of 5 cm to 5 m that go into the wall by 1 mm to 7 cm.

## Verification

Tests named `req_phys_020_*` in `crates/vibe-physics/tests/character_walk.rs` (criteria 1 to 5 and 7 to 9) and `crates/vibe-physics/tests/character_push.rs` (criterion 6). They run an `App` with `PhysicsPlugin` frame by frame, one fixed step a frame, and read the `Transform`, `CharacterState` and `StepPoses` of the character. For criterion 9 a character walks 84 m along the wall; the tests of the same name in `crates/vibe-physics/src/cast/tests/walls.rs` check single casts of 4 shapes on both kinds of wall, 12 moves from 800 places each at a wall of 100 m, and `tests_2d.rs` does so in 2D.

## Notes

[REQ-PHYS-033](REQ-PHYS-033.md) applies on a translating 3D platform. Walking uses world axes relative to a translating 3D deck. The reported velocity includes the actual motion of the rider after collisions.

The warning that criterion 8 logs is not checked by a test.

A character steps onto a step and up a slope by REQ-PHYS-021, and falls by REQ-PHYS-022.
