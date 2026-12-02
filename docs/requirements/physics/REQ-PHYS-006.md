# REQ-PHYS-006: Physics results respect the entity hierarchy

| Field | Value |
|---|---|
| ID | REQ-PHYS-006 |
| Area | Physics |
| Priority | High |
| Status | Proposed |
| Source | Finding #9, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-physics` |

## Requirement

When writing a simulated pose back to the ECS, the physics system SHALL convert the world pose into the entity's local `Transform` using its parent's world transform.

## Rationale

The rapier world pose is written directly into the local `Transform` (`crates/vibe-physics/src/systems.rs:477-509`), which is wrong for any body with a parent.

## Acceptance criteria

1. A dynamic body that is a child of an entity translated by (10, 0, 0) has a `GlobalTransform` equal to its rapier pose after write-back.
2. A body without a parent is written back exactly as before.
3. The entity's scale is preserved by the write-back.

## Verification

Unit test with a parented body, comparing `GlobalTransform` with the rapier pose after one step.
