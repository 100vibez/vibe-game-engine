# REQ-PHYS-021: A character climbs steps and slopes up to its limits

| Field | Value |
|---|---|
| ID | REQ-PHYS-021 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #563; [ADR-0025](../../decisions/ADR-0025-character-controller.md) |
| Crates | `vibe-physics` |

## Requirement

A character that walks SHALL climb a step not higher than `CharacterController::max_step_height` and a slope not steeper than `max_slope_degrees`, SHALL be stopped by a higher step and a steeper slope, and SHALL slide down a slope steeper than `max_slope_degrees` on which it stands.

## Rationale

Levels have stairs, kerbs and ramps. Shipped engines set the same two limits: the height of a step and the angle of a floor. The defaults, 0.3 m and 45°, and where they come from are in ADR-0025.

Rapier's own step climbing does not climb at the speed of a walk (ADR-0025, finding 1), so the engine climbs steps itself.

## Acceptance criteria

The test character of REQ-PHYS-020, with the default settings: steps up to 0.3 m, slopes up to 45°.

1. A character that walks at 2 m/s for two seconds towards a step 0.1, 0.2 or 0.28 m high stands on the step at its height, within 1 cm, more than 3.5 m from where it started.
2. Towards a step 0.32 or 0.5 m high it stays on the floor, within 1 cm, before the step.
3. It walks up ten steps 0.18 m high and 0.28 m deep, and stands on the top at 1.8 m, within 1 cm. It walks down them again and is grounded in every step of the way.
4. A character that walks at 3 m/s for three seconds up a ramp of 20° or 40° rises more than 2 m.
5. Up a ramp of 50° or 60° it rises less than 0.15 m.
6. A character left on a ramp of 30° moves by less than 1 cm in half a second, and is grounded and not sliding.
7. A character left on a ramp of 60° goes down more than 0.5 m in half a second, and is sliding and not grounded.
8. A character that walks at 0.002, 0.005 or 0.03 m/s climbs a step 0.1 or 0.28 m high too, within 1 cm, with 60 steps of the simulation in a second, and at 0.005 m/s with 240. A step 0.32 or 2.5 m high stops it.

## Verification

Tests named `req_phys_021_*` in `crates/vibe-physics/tests/character_walk.rs`. The steps and the ramps are static boxes.

## Notes

[REQ-PHYS-033](REQ-PHYS-033.md) applies on a translating 3D platform. The same walkable shape test decides support at the edge of a translating deck, including partial overhang.

A step is limited by the height of its top over the ground that the character stands on, so a character that stands on the edge of a step goes on to the next step of a stair, and does not climb a step higher than the limit by going over its edge in small steps.

A character slides down a steep slope as a body without friction would: gravity along the slope.

What decides for a slow character is its way in one step of the simulation. Until #1468 a way under 0.1 mm did not climb: 0.006 m/s with 60 steps in a second, 0.024 m/s with 240. A way under 0.01 mm does not move the character on flat ground either; that limit is the library's.
