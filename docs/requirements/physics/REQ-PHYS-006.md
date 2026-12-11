# REQ-PHYS-006: Physics results respect the entity hierarchy

| Field | Value |
|---|---|
| ID | REQ-PHYS-006 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Finding #9, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

When writing a simulated pose back to the ECS, the physics system SHALL convert the world pose into the entity's local `Transform` using its parent's world transform.

## Rationale

The rapier world pose is written directly into the local `Transform` (`crates/vibe-physics/src/systems.rs:477-509`), which is wrong for any body with a parent.

The rationale describes the code before issue #306.

## Acceptance criteria

1. A dynamic body that is a child of an entity translated by (10, 0, 0) has a `GlobalTransform` equal to its rapier pose after write-back.
2. A body without a parent is written back exactly as before.
3. The entity's scale is preserved by the write-back.

## Verification

Tests named `req_phys_006_*` in `crates/vibe-physics/tests/poses.rs`, with a `vibe_core::App`, `CorePlugin` and `PhysicsPlugin`. They compare `GlobalTransform` with the pose of the body after 30 steps.

## Notes

**As built (issue #306).** The world transform of the parent is computed from the `Transform`s above the entity. A parent that the simulation moves counts as being where its own body is, so the result does not depend on which of the two is written first.

With a parent whose scale differs between the axes and that is also turned, a rotation of the child cannot be written exactly as a position and a rotation under the parent. The position is exact; the rotation is the nearest one.
