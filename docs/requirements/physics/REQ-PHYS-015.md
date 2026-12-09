# REQ-PHYS-015: Every time-step mode that can be configured is implemented

| Field | Value |
|---|---|
| ID | REQ-PHYS-015 |
| Area | Physics |
| Priority | Medium |
| Status | Verified |
| Source | Issue #50; `crates/vibe-physics/src/config.rs` (`PhysicsTimestep`, `PhysicsConfig::dt`) |
| Crates | `vibe-physics` |

## Requirement

One value SHALL hold the length of a step of the simulation: the step of the fixed phase of the engine (`FixedTime`). Each physics step SHALL advance the simulation by that length, and `PhysicsConfig` SHALL hold no step length of its own.

## Rationale

`PhysicsTimestep` has two variants. `Fixed(f32)` works: `physics_step` copies `PhysicsConfig::dt()` into rapier's integration parameters. `Variable` is documented as "Variable timestep using frame delta time", but `PhysicsConfig::dt` returns `1.0 / 60.0` for it, and `physics_step` does not read `Time`. `Variable` therefore behaves exactly as the default, `Fixed(1.0 / 60.0)`. The unit test `test_timestep_dt` in `config.rs` asserts that value. No other code in the workspace uses `Variable`.

## Acceptance criteria

1. With a step of `FixedTime` of 1/120 s and gravity (0, -9.81, 0), a body in free fall has a vertical velocity of -9.81 m/s ± 1% after 120 steps.
2. With the default step the same velocity is reached after 60 steps.
3. `vibe-physics` has no type and no field that holds a step length or stands for a variable step.
4. Reading a `PhysicsConfig` from data that has a time step fails with an error.

## Verification

`req_phys_015_a_step_advances_by_the_fixed_step_of_the_engine` in `crates/vibe-physics/tests/plugin.rs` (criteria 1 and 2), and `req_phys_015_data_with_a_time_step_is_refused` in `crates/vibe-physics/src/config.rs` (criterion 4). Criterion 3 is checked by inspection.

## Notes

Design choice: remove `Variable`. REQ-PHYS-003 puts the physics step in the fixed-timestep schedule, which already makes the simulation independent of the frame rate. A variable step would be a second path beside that schedule, and the result of a rapier step depends on its length, so the same scene would behave differently at different frame rates.

Alternative: implement `Variable` as documented, one step per frame with the frame's delta, limited to a maximum length. Then criteria 3 and 4 are replaced by: with `Variable`, a body in free fall covers the same distance (± 5%) after one second at 30, 60 and 144 Hz.

When REQ-PHYS-003 is implemented, the step of the fixed schedule (REQ-CORE-002) and `PhysicsTimestep::Fixed` must be one value. Which of the two holds it is left to that work.

A step length that is zero, negative or not finite is passed to rapier unchecked today. This requirement does not cover it.

**As built (issue #302), with a change of the requirement.** The text before this change asked that `PhysicsConfig` accept only a fixed step, and left open which of the two values holds the step once physics runs in the fixed phase. That work chose `FixedTime`: the systems of a game in `FixedStep` and the simulation then have one rate, and there is one place to set it. So `PhysicsTimestep`, the field `PhysicsConfig::timestep`, `with_timestep` and `dt` are removed, and the requirement and its criteria 1, 3 and 4 are rewritten to say that. `PhysicsConfig` refuses fields it does not know, so data written for the old type is an error and not a step length that is silently dropped.

The rationale above describes the code before this change. The alternative that was not taken: keep `PhysicsTimestep::Fixed` and copy it into `FixedTime`, which gives two places to set one value.
