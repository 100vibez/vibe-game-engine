# ADR-0113: A character in 2D is the kinematic controller of 3D, built from the same source, and a collider can be solid from one side

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#901) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-PHYS-030, REQ-PHYS-031. Issue #848, follows [ADR-0025](ADR-0025-character-controller.md), [ADR-0079](ADR-0079-physics-in-2d-beside-3d.md) and [ADR-0108](ADR-0108-colliders-from-tiles.md) |

## Context

Checked on `develop` at 46e72151:

- `vibe-physics` and `vibe-physics-2d` are built from one source with `cfg(dim3)` or `cfg(dim2)` (ADR-0079). The character controller of ADR-0025 (`crates/vibe-physics/src/character/`, about 690 lines) was built for 3D only: `lib.rs` had `#[cfg(dim3)] mod character`, and the plugin added `move_characters` only in 3D. ADR-0025 says "The 2D build has no character controller".
- The controller is a `CharacterController`, a `CharacterMotion` that the game sets and a `CharacterState` that the system writes. The entity has a body kinematic by position and a collider. The system sweeps the shape with the kinematic controller of the library, finds the ground with a sweep and a short ray, climbs steps itself and pushes dynamic bodies by its mass (ADR-0025). The 3D controller does not carry a character on a moving platform (ADR-0025, consequences).
- What in the code was of 3D: `Vec3` in the types and the moves, `rapier3d` in the paths, "across" as X and Z (`Vec3::new(x, 0.0, z)`), and the width of a shape as the larger of its half extents along X and Z. `rapier2d` 0.36 has the same `KinematicCharacterController`, queries and casts with `Vec2`.
- `examples/platformer` moves a dynamic box with its rotation locked. It sets the speed along X, sets the speed along Y for a jump, and decides that it stands with a `shape_cast` 0.05 down. It has no platform that a character jumps through from below.
- Neither crate has colliders solid from one side. Rapier has two parts for them: a hook of the step that changes the contacts of a pair (`PhysicsHooks::modify_solver_contacts`), with a helper `update_as_oneway_platform` that keeps a contact whose normal is within an angle of an allowed normal; and a filter of pairs (`filter_contact_pair`). The kinematic controller of the library only sees what the filter of its queries lets through (`QueryFilter::predicate`).
- Read in the code of `rapier2d` 0.36 and found by the tests of this branch:
  1. A body that moves towards a fixed collider gets contacts only once it is in it, by up to its move in a step: a box at 4 m/s was 1.7 cm in a wall when the hook first saw a contact.
  2. A fast body that would pass a fixed collider in a step is stopped by a sweep of the library (always on, without `Ccd`). The sweep asks the filter of pairs, and not the hook of contacts. Without the filter a box at 50 m/s from below stopped under a one-way platform for a step.
  3. A manifold of a body that has passed half through a box can keep a normal that points back into it. Keeping such a pair held pulled a box back through a wall.

## Options considered

### 1. Kinematic or dynamic

1. **Kinematic: the controller of ADR-0025 in 2D.** The same component, motion and state; the same rules for steps, slopes, snap, jump, push and ground; the same tests, in 2D. A body kinematic by position, swept through the world, as in 3D. The platformer changes its character to three components and sets `walk` and `jump`.
2. **Dynamic: a controller that sets the velocity of a dynamic body with its rotation locked**, as the platformer does now. The solver handles contacts, and other bodies push the character. But slopes make it slide, steps stop it or throw it up (ADR-0108, Seams, for a box at a seam), a jump depends on the friction of the ground, and "grounded" is a cast of the game. 2D and 3D would have two controllers with two sets of rules. The engine has a dynamic character nowhere.

### 2. How the code serves both

1. **One source**, as for the rest of the crate: a type `Vector` in `character/mod.rs` that is `Vec2` or `Vec3`, a function `across` that drops the part along Y, and `crate::rapier` in the paths. The rules are written once; a change of the controller is tested in both builds.
2. **A copy for 2D**: 690 lines more, and every fix made twice.

### 3. How a game says that a collider is solid from one side

1. **A component `OneWay { normal: Vec2 }`** on the entity of the collider, the normal in the frame of the entity, +Y by default. Any shape can have it, also `Segments`; it turns with the entity; the `Collider` stays as it is.
2. **A field of `Collider`.** Every collider of 2D and 3D carries it, and the 3D build has no use for it.
3. **A flag "from above" only**, without a direction. Shorter, but a wall that lets bodies through to one side cannot be made.

### 4. The rule

1. **The contact normal**, as the helper of the library: a contact is kept when its normal is within an angle of the allowed one. A body on the edge of a platform touches it with a corner, whose normal is steep, so the body slips through the edge; and the normal can point the wrong way (finding 3).
2. **Where the body is**: a one-way collider holds a body that is wholly on its solid side, measured along the normal from the farthest point of the collider to the nearest point of the body, within a tolerance (1 cm). It does not depend on the corner that touches. For the bodies of the simulation, three additions from the findings: the body also counts as on the solid side when it was there before its last move (finding 1); a pair that was held stays held while it has contacts whose normal points out of the solid side (a body that landed sinks in for a few steps); and the filter of pairs lets a one-way collider touch a body only while the middle of the body is on the solid side (finding 2). For a character, whose sweep is exact, the rule is the first part only, read where the character is when the step starts.

### 5. Dropping through

1. **`PassOneWay`, a component on a body or a character**: while it has it, no one-way collider holds it. A body that is partly in a one-way collider when the component is removed goes on through, by the rule.
2. **`CharacterMotion::drop`, a request used by the next step**, as `jump`: a character that stands on one-way ground drops through it. The step lets no one-way collider hold it and moves it down by its skin and the tolerance, so that the next steps find it in the collider and let it fall on through.

### 6. Tiles

1. **`TileColliders::one_way`**: the colliders of the layer are only the upper edges of its solid tiles, each with `OneWay`. The other edges are left out: a body inside a platform of tiles that are two thick would stand on the lower edge.
2. Nothing: a game puts `OneWay` on the colliders that `TileColliders` makes. They are made again when a tile changes, and the lower edges hold a body that is inside the tiles.

## Decision

**Recommendation: 1.1, 2.1, 3.1, 4.2, 5.1 with 5.2, 6.1.** Implemented in the same branch:

- `character/` is built for both dimensions. In 2D, `CharacterMotion::walk` and `CharacterState::velocity` are `Vec2`, and `CharacterMotion` has `drop`. `move_characters` is in the chain of both plugins, at the place it has in 3D (ADR-0105 orders the two chains).
- `crates/vibe-physics/src/one_way/`, built for 2D only: `OneWay`, `PassOneWay`, the system `sync_one_way` (before `move_characters` and the step, so a component counts from the step in which it was added), the hook of the step (`hooks.rs`) and the filter of the queries of a character (`character.rs`). `physics_step` passes the hook in 2D and none in 3D.
- `TileColliders::one_way` in `vibe-engine` (two fields and a filter of the pieces in `remake.rs`).

## Consequences

- A 2D game makes a character with `RigidBodyType::KinematicPositionBased`, a `Collider` (a capsule or a box) and a `CharacterController`, sets `CharacterMotion` and reads `CharacterState::grounded`, as a 3D game does. The defaults of ADR-0025 are in metres; a game with other units, as the platformer with tiles of 1, sets `max_step_height`, `snap_to_ground`, `skin` and `jump_height` to its scale.
- What ADR-0025 leaves out holds in 2D too: acceleration and control in the air belong to the game, a character is not carried by a moving platform, and has no limit of force when it pushes.
- A one-way collider is held by the rule above, for bodies and characters alike. A body that is partly in one, from any side, passes through it. A body that falls onto a one-way platform lands as on a platform that is solid from every side (the test compares the two paths).
- The step in 2D asks the hook for each pair with a one-way collider; 3D is as it was.
- The tolerance of 1 cm is a length of the world: in a game whose units are much larger than a metre, a body that rests on a one-way collider and sinks in deeper is held by the mark of the pair, and not by the tolerance.
- Ray and shape casts of `PhysicsWorld` hit a one-way collider from every side.
- `OneWay`, `PassOneWay`, the 2D `CharacterController` and `TileColliders::one_way` are not in the component registry, as no 2D component is yet (#846).

## Public names

For the maintainer to choose. An alternative is in brackets.

- `vibe-physics-2d`: `OneWay { normal }` (`SolidFrom { side }`, `OneWayCollider`), `OneWay::new`, `PassOneWay` (`DropThrough`), `sync_one_way`; `CharacterMotion::drop` (`drop_through`).
- `vibe-physics-2d` gets the names of the 3D controller: `CharacterController`, `CharacterMotion`, `CharacterState`, `move_characters`.
- `vibe-engine`: `TileColliders::one_way`, the field and the method (`from_above`).

## Not decided here

- One-way colliders in 3D. The rule and the hook have nothing of 2D but the types.
- Moving platforms that carry a character, in 2D and 3D.
- Slopes made of tiles.

## Amendment of 21 December 2026 for the scope of platform carry

**Status of this amendment.** Proposed. Merging the pull request that adds this record is the maintainer's acceptance.

**Serves** REQ-PHYS-030 and REQ-PHYS-033 (#1143). The amendment to [ADR-0025](ADR-0025-character-controller.md) resolves the open platform question above in 3D only. Extending carry through the shared controller to 2D would also need rules for dropping through a moving one-way platform. Keep the existing 2D movement and one-way filters. Check the exclusion with `req_phys_030_a_stationary_rider_does_not_gain_3d_carry`.
