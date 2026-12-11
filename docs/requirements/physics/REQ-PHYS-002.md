# REQ-PHYS-002: Persistent forces do not accumulate

| Field | Value |
|---|---|
| ID | REQ-PHYS-002 |
| Area | Physics |
| Priority | Critical |
| Status | Verified |
| Source | Finding #4, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

An `ExternalForce` component SHALL apply its force and torque once per physics step, so that a constant component value produces a constant acceleration.

## Rationale

`apply_forces` calls rapier's `add_force` every frame without resetting (`crates/vibe-physics/src/systems.rs:306`). `add_force` accumulates, so the applied force grows with every frame. The call also passes `wake_up = true` unconditionally, so bodies never sleep.

The rationale describes the code before issue #302.

## Acceptance criteria

1. A body of mass 1 kg with a constant force of 1 N and no gravity has velocity 1 m/s ± 1% after one simulated second.
2. Removing the `ExternalForce` component stops the acceleration in the next step.
3. A body whose `ExternalForce` is zero is allowed to sleep.

## Verification

Unit tests stepping a `PhysicsWorld` and asserting velocity after a known number of steps.

## Notes

**As built (issue #302).** `apply_forces` takes the force of the step before away and adds the force of the component, in every step. It wakes the body only when the force or the torque is not zero. A body whose `ExternalForce` was removed has its force taken away in the next step. The tests are `req_phys_002_*` in `crates/vibe-physics/tests/plugin.rs`. It is implemented with REQ-PHYS-001 because the plugin now runs this system.
