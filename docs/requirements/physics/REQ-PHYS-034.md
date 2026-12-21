# REQ-PHYS-034: A 3D collider has a position and a rotation relative to its entity

| Field | Value |
|---|---|
| ID | REQ-PHYS-034 |
| Area | Physics |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #673, part of #558, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/673#issuecomment-7916853112) |
| Crates | `vibe-physics`, `vibe-engine` |

## Requirement

A 3D collider SHALL touch, move and answer queries as its shape placed and turned relative to the entity, with the entity's origin still the origin of its body.

## Rationale

A crate model 0.34 m high can start at its base. At unit scale its box needs a centre 0.17 m above that base. In the Courtyard the box and its picture have separate entities. A static triangle collider can follow the nodes of a loaded model, but cannot replace the moving box or supply its contacts without the model file.

## Acceptance criteria

1. Zero displacement and no turn give today's result, including when both are omitted. Let P, R and S be position, rotation and **signed** scale from the same world transform decomposition as the body at creation. Use the body's current pose as it moves. Without a body use the entity's world pose. For local displacement d in metres and local rotation Q, the shape origin is P + R(S × d) and its orientation is R Q (apply Q first, then R). Here × multiplies matching axes. Scale the geometry by the **absolute** values of S on its own axes before the local turn (REQ-PHYS-005). Q does not turn d. A shape with off-centre points retains them.
2. This applies to every 3D shape, with or without a body, for the body kinds already supported by that shape. For a model, first place the chosen meshes by their nodes (REQ-PHYS-025), then apply criterion 1 once. Two instances sharing a model may have different offsets. Waiting, failure and replacement still follow REQ-PHYS-027. The first usable step uses the latest offset. Triangle meshes remain static. A primitive still works with a missing visual model.
3. On creation in either component order, adding or removing a body later, and changing the offset, shape, scale or entity pose, the next physics step uses the composed pose. A collider stays in place on detachment and no old copy remains. An offset edit alone leaves the body's pose and linear and angular velocities intact before simulation. Write-back preserves the entity pivot, scale and parent relationship. Repeated steps never accumulate the offset.
4. Rays, shape casts, solid contacts and sensor overlaps find the displaced surface and report the owning entity wherever the same centred fixture placed there would. The vacated space is clear. Groups, sensor response and impact reporting still apply. Character sweeps, ground checks, stair clearance and push contacts use the displaced and turned shape. Up remains world Y. The body pivot receives just the resulting displacement once, keeping its own orientation. A push uses the actual contact point and the same once-per-body rule as REQ-PHYS-023.
5. For a dynamic solid of unchanged density, moving and turning the shape preserves mass, moves its centre of mass with the shape and turns its inertia axes. In free rotation the centre of mass follows its linear velocity and the entity pivot follows the rotating body. A contact at the same point gives the same linear and angular response as for an identical shape with the same world pose and initial centre-of-mass velocity and angular velocity.

## Verification

Tests named `req_phys_034_*`:

- `crates/vibe-physics/tests/collider_offsets.rs` checks signed displacement, absolute scaling, rotation order, all explicit shape families, a translated and rotated parent, attachment, edits and detachment, mirrored body write-back, mass and free spin, and a turned capsule compared against a centred control through a low step and high wall.
- `crates/vibe-engine/tests/model_colliders.rs` and `crates/vibe-engine/tests/model_collider_wait.rs` check separate poses for two instances and changing the pose before cooking completes.
- Existing pose, character, sensor, impact and 2D tests cover unchanged behavior.

Remaining verification includes direct paired offset-versus-centred sensor and push measurements, both kinds of kinematic motion and the off-centre strike comparisons of criteria 4 and 5.

## Notes

At `7e714a48`, `world.rs::add_collider` sets the attached pose to identity, `sync.rs` builds the scaled shape and `character/movement.rs` starts casts at the body pose in `crates/vibe-physics/src`. A change only at creation would miss later updates and character movement. The body start in `movement.rs` currently serves both casts and the final body target. Moving both starts to the shape would shift the pivot again each step.

G2 accepts scaling before the turn to keep a box rectangular under unequal scale. This can differ from a mesh rotated beneath a scaled parent. Existing limits on shear, singular transforms and later changes to a parent alone remain (REQ-PHYS-004 to 006). ADR-0165 records the public API, scene format, scaling and character pivot design. Changes to movement policy, including moving platforms (#1143), are separate. No compound shapes, 2D offsets or changes to the demo.
