# REQ-CORE-002: Fixed-timestep schedule

| Field | Value |
|---|---|
| ID | REQ-CORE-002 |
| Area | Core runtime |
| Priority | High |
| Status | Verified |
| Source | Finding #6, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core` |

## Requirement

The engine SHALL provide a fixed-timestep schedule that runs zero or more times per frame from an accumulator, with a configurable step and a cap on the number of steps per frame.

## Rationale

The only time source is the variable frame delta, and the delta is not clamped. Simulation code has no way to run at a rate independent of the display.

## Acceptance criteria

1. With a step of 1/60 s, the fixed schedule runs 60 ± 1 times per simulated second at frame rates of 30, 60 and 144 Hz.
2. A single long frame runs at most the configured maximum number of steps and discards the remaining time.
3. Systems in the fixed schedule read a constant delta equal to the configured step.
4. An interpolation factor (accumulator remainder divided by the step) is available to rendering systems.

## Verification

Tests named `req_core_002_*` in `crates/vibe-core/tests/fixed_step.rs` set the length of each frame in `Time` and count the runs of a system of the phase `FixedStep`.

## Notes

REQ-PHYS-003 depends on this.

The resource is `FixedTime`: `step` (1/60 s by default), `max_steps` (8 by default) and `interpolation`. A system of the phase reads the step from `Time::delta`; the time of the frame is back in `Time` when the phase is over.

[REQ-CORE-010](REQ-CORE-010.md) gives the fixed step its place in the frame, the phase `FixedStep`. [REQ-CORE-013](REQ-CORE-013.md) gives the clock that a test drives, and the upper limit of a frame.
