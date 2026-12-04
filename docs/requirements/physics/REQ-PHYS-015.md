# REQ-PHYS-015: Every time-step mode that can be configured is implemented

| Field | Value |
|---|---|
| ID | REQ-PHYS-015 |
| Area | Physics |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #50; `crates/vibe-physics/src/config.rs` (`PhysicsTimestep`, `PhysicsConfig::dt`) |
| Crates | `vibe-physics` |

## Requirement

`PhysicsConfig` SHALL accept only a fixed step length in seconds, and each physics step SHALL advance the simulation by that length.

## Rationale

`PhysicsTimestep` has two variants. `Fixed(f32)` works: `physics_step` copies `PhysicsConfig::dt()` into rapier's integration parameters. `Variable` is documented as "Variable timestep using frame delta time", but `PhysicsConfig::dt` returns `1.0 / 60.0` for it, and `physics_step` does not read `Time`. `Variable` therefore behaves exactly as the default, `Fixed(1.0 / 60.0)`. The unit test `test_timestep_dt` in `config.rs` asserts that value. No other code in the workspace uses `Variable`.

## Acceptance criteria

1. With `PhysicsTimestep::Fixed(1.0 / 120.0)` and gravity (0, -9.81, 0), a body in free fall has a vertical velocity of -9.81 m/s ± 1% after 120 steps.
2. With the default configuration the same velocity is reached after 60 steps.
3. `PhysicsTimestep` has no variant that stands for a variable step.
4. Reading a `PhysicsConfig` from data whose time step is `"Variable"` fails with an error.

## Verification

Tests to be written in `crates/vibe-physics/tests/timestep.rs`, named `req_phys_015_*`. Criteria 1 and 2 step a `PhysicsWorld` through `physics_step` and assert the velocity of the body. Criterion 4 deserialises a `PhysicsConfig` from JSON. Criterion 3 is checked by inspection.

## Notes

Design choice: remove `Variable`. REQ-PHYS-003 puts the physics step in the fixed-timestep schedule, which already makes the simulation independent of the frame rate. A variable step would be a second path beside that schedule, and the result of a rapier step depends on its length, so the same scene would behave differently at different frame rates.

Alternative: implement `Variable` as documented, one step per frame with the frame's delta, limited to a maximum length. Then criteria 3 and 4 are replaced by: with `Variable`, a body in free fall covers the same distance (± 5%) after one second at 30, 60 and 144 Hz.

When REQ-PHYS-003 is implemented, the step of the fixed schedule (REQ-CORE-002) and `PhysicsTimestep::Fixed` must be one value. Which of the two holds it is left to that work.

A step length that is zero, negative or not finite is passed to rapier unchecked today. This requirement does not cover it.
