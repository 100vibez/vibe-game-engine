# REQ-PHYS-004: Changes to ECS components reach the physics world

| Field | Value |
|---|---|
| ID | REQ-PHYS-004 |
| Area | Physics |
| Priority | High |
| Status | Proposed |
| Source | Finding #7, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

Changes made to physics-related components after creation SHALL be applied to the corresponding rapier body before the next step.

## Rationale

Synchronisation from the ECS happens only when a body is created (`crates/vibe-physics/src/systems.rs:23-101,512-536`). Initial velocity is ignored, kinematic bodies cannot be driven, and edits to `Transform` are overwritten by the write-back.

## Acceptance criteria

1. A body spawned with a non-zero `Velocity` moves with that velocity in the first step.
2. Changing the `Transform` of a kinematic body moves the body and pushes dynamic bodies in its path.
3. Changing the `Transform` of a dynamic body teleports it; the next write-back does not restore the old pose.
4. Changing `Velocity` on an existing body takes effect in the next step.
5. Unchanged components cause no writes to rapier (change detection is used).

## Verification

Unit tests per component, each changing a value after creation and stepping once.
