# REQ-PHYS-003: Simulation speed is independent of frame rate

| Field | Value |
|---|---|
| ID | REQ-PHYS-003 |
| Area | Physics |
| Priority | High |
| Status | Implemented |
| Source | Finding #6, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

The physics step SHALL run in the fixed-timestep schedule, so that simulated time advances at the same rate regardless of the display refresh rate.

## Rationale

`physics_step` advances the world by a fixed 1/60 s once per rendered frame (`crates/vibe-physics/src/systems.rs:394`). At 144 Hz the simulation runs 2.4 times too fast.

The rationale describes the code before issue #302.

## Acceptance criteria

1. A body in free fall covers the same distance (± 2%) after one second of wall-clock time at frame rates of 30, 60 and 144 Hz.
2. Rendered poses are interpolated between the last two physics states.
3. Pausing the simulation through `PhysicsConfig` stops stepping without accumulating time.

## Verification

Integration test driving the app with synthetic frame deltas at three rates.

## Notes

Depends on REQ-CORE-002.

**As built (issue #302).** The systems of physics are in the phase `FixedStep`, and `physics_step` advances by `Time::delta`, which in that phase is the step of `FixedTime`. While `PhysicsConfig::paused` is set the step is skipped; the time of those fixed steps is not kept. The tests are `req_phys_003_*` in `crates/vibe-physics/tests/plugin.rs`. The test of criterion 1 runs one second of frames and half a step more, so that the rounding of the last frame does not decide whether the last step has run.

**Criterion 2 is open**, so the status is `Implemented`: the drawn pose is that of the last step. Interpolation needs the two last poses of each body and a reader in the code of the renderer; it is its own piece of work.
