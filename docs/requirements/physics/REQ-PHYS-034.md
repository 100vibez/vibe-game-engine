# REQ-PHYS-034: A 3D collider has a position and a rotation relative to its entity

| Field | Value |
|---|---|
| ID | REQ-PHYS-034 |
| Area | Physics |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #673, part of #558 |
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

Planned `req_phys_034_*` tests, with generated geometry and fixed steps of 1/60 s:

- **1–3.** In `crates/vibe-physics/tests/poses.rs` use a box of half-extents (0.5, 0.25, 0.125), S = (2, 1, 1), d = (1, 0, 0), Q = +90° about Z, P = (5, 0, 0), R = +90° about Y. Expect centre (5, 0, −2), world half-extents (0.125, 1, 0.25), top at y = 1 within 0.0001 m. Cast down through the centre, beside the short edge and through the old origin. Repeat under a translated and rotated parent and with identity offsets. Separately take an unturned entity at the origin with scale (1, −1, 1) and d = (1, 2, 0). Its decomposed scale (−1, 1, 1) and 180° Z turn must put the box at (1, −2, 0), like a child at d. Confirm hits there and misses at (−1, −2, 0) and (1, 2, 0). Exercise each shape against a separately placed control. In `vibe-engine` extend the model collider and waiting tests with two instances, an asymmetric node, a changed offset during cooking and a failed load.
- **3–4.** In `crates/vibe-physics/tests/collider_offsets.rs` exercise attachment, removal, edits and both kinds of kinematic motion. Check the first step and 120 unchanged steps. Compare a moving gate, a sensor plate and an off-centre character with centred controls. Check hit distances and normals, allowed and excluded pairs, start and stop entities, no sensor push, impact point and character ground and wall clearance. Use the existing character skin and compare displacements within 1 mm.
- **4.** In the character walk, fall and push suites compare an offset capsule turned 90° about Z with a centred capsule whose body starts at the same shape pose. With the same inputs check ground, a low step, a blocked high step and a dynamic box strike. Compare collider paths within 1 mm, grounded state, push point within 1 mm and box velocities within 0.01 m/s and 0.01 rad/s. Check that the offset body's pivot stays separated from its collider by the prescribed vector. Repeat upright.
- **5.** In the collider offset tests compare a displaced, turned unequal-sided box with the centred control in zero gravity. Check mass and principal moments within 0.1%, centre within 0.0001 m and principal directions up to sign (absolute dot product at least 0.999). Check a free spin for 60 steps and an off-centre strike, comparing centre paths within 1 mm and velocities after impact within 0.01 m/s and 0.01 rad/s. Run the existing 2D suites as regression checks.

## Notes

At `7e714a48`, `world.rs::add_collider` sets the attached pose to identity, `sync.rs` builds the scaled shape and `character/movement.rs` starts casts at the body pose in `crates/vibe-physics/src`. A change only at creation would miss later updates and character movement. The body start in `movement.rs` currently serves both casts and the final body target. Moving both starts to the shape would shift the pivot again each step.

G2 proposes scaling before the turn to keep a box rectangular under unequal scale. This can differ from a mesh rotated beneath a scaled parent. Existing limits on shear, singular transforms and later changes to a parent alone remain (REQ-PHYS-004 to 006). Before implementation reconcile the pose wording of REQ-PHYS-005 and the origin ray in REQ-PHYS-011 criterion 3 at acceptance, and review ADR-0025 and ADR-0030 at G3. At G3 settle the public API, invalid runtime input handling and how to keep the character's movement and body pivot consistent. Changes to movement policy, including moving platforms (#1143), are separate. No compound shapes, 2D offsets or changes to the demo.
