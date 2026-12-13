# REQ-PHYS-026: A collider made from a model has the scale of its entity

| Field | Value |
|---|---|
| ID | REQ-PHYS-026 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #582; item G6 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-physics`, `vibe-engine` |

## Requirement

The shape of a collider made from a model (REQ-PHYS-025) SHALL have the scale of its entity in the world, on each axis, when the collider is made and after the scale of the entity changes.

## Rationale

A level puts one model at many sizes: a floor tile stretched to a room, a rock made taller. The model is drawn with the scale of the `Transform`, so the collider has to be as large as the picture, or bodies float above it or sink into it.

## Acceptance criteria

1. A floor model 1 m wide, on an entity with the scale (4, 1, 2), is hit by a ray straight down at x = 1.9 and at z = 0.9, and not at x = 2.1 or at z = 1.1.
2. The convex hull of a box model 0.5 m high, on a dynamic entity with the scale (1, 4, 1), rests on the ground with its centre at 1 m ± 0.02.
3. A floor model 1 m wide with the scale 1 is not hit at x = 1.5. After the scale of the entity is set to (4, 1, 4), a ray at x = 1.5 hits it in the next step, and after the scale is set back to 1, it misses again.

## Verification

Tests in `crates/vibe-engine/tests/model_colliders.rs`: `req_phys_026_the_shape_has_the_scale_of_the_entity` (criteria 1 and 2) and `req_phys_026_a_change_of_scale_resizes_the_shape` (criterion 3).

## Notes

The scale is that of the entity in the world: its `Transform` and those of its parents. This is the rule of every collider (see [Physics](../../systems/physics.md#collider)); a change of the scale of a parent is not followed, as for any collider.

The shape is cooked once without a scale and scaled when physics makes the collider. Scaling copies the points and the tree of boxes of the library, which is much quicker than cooking (REQ-PHYS-028 measures the frame that does it). An entity with the scale 1 shares the cooked shape with the others.
