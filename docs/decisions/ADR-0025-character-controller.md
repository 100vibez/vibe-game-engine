# ADR-0025: A character is a component and a system in the fixed step, on Rapier's controller

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-PHYS-020 to REQ-PHYS-024. Issue #563, item G3 of the demo game (#558) |

## Context

The player of the demo game walks, jumps, climbs steps and pushes boxes (`devlog/roadmap/demo-game.md`). A dynamic body is a poor player: it tips over, slides on slopes, bounces at steps and cannot be steered exactly. Shipped engines use a kinematic shape that is swept through the world instead, a character controller. The engine has none (`docs/systems/physics.md`, "Not working yet"). Rapier 0.36 has one, `rapier3d::control::KinematicCharacterController`, which the engine does not use.

The record decides what the engine offers over Rapier's controller, how a moving character meets the drawing between two steps of [ADR-0022](ADR-0022-poses-between-two-steps.md), who owns gravity, jumps and velocity, and how a character pushes dynamic bodies.

### What shipped engines offer

**Unity, `CharacterController`.** A capsule that "is not affected by forces and will only move when you call the Move function" ([script reference](https://docs.unity.com/en-us/engine/current/script-reference/unityengine/charactercontroller)). The game calls `Move(motion)` with a displacement, in its own update. "CharacterController.Move does not use gravity": the game adds gravity itself, as the example of [`Move`](https://docs.unity.com/en-us/engine/current/script-reference/unityengine/charactercontroller/move) does. `SimpleMove(speed)` takes a velocity and applies gravity. The settings ([manual](https://docs.unity.com/en-us/engine/current/manual/physics-section/physics-overview/character-control-section/class-character-controller)):

- `slopeLimit`: the controller climbs only slopes less steep than this, in degrees. The example of the script reference uses 45.
- `stepOffset`: it steps up a stair only if it is closer to the ground than this. The manual says "between 0.1 and 0.4 for a 2 meter sized human".
- `skinWidth`: two colliders can come this close; "a good setting is to make this value 10% of the Radius", and more than 0.01.
- `minMoveDistance`: a move shorter than this does nothing; "should be left at 0".
- `isGrounded`, `collisionFlags` and `velocity` report the last move. `velocity` is measured, not an input.

It "does not automatically push Rigidbodies away"; the example of [`OnControllerColliderHit`](https://docs.unity.com/en-us/engine/current/script-reference/unityengine/monobehaviour/oncontrollercolliderhit) sets the velocity of a body that it hits.

**Unreal, `UCharacterMovementComponent`.** A component of the character that owns all of its motion, in movement modes: walking, falling, swimming, flying ([`MovementMode`](https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/MovementMode?application_version=4.27)). The game gives an input vector and calls `Jump`; the component accelerates, brakes, falls and lands ([`CharacterMovementComponent`](https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/CharacterMovementComponent?application_version=4.27)). Defaults, from the constructor in the source of UE4 ([a public copy](https://gist.github.com/NoirMorilec/1ebe1a6f742c193101265a928b90c897); not checked against UE5):

- `MaxStepHeight` 45 cm, "maximum height character can step up".
- Walkable floor: `SetWalkableFloorZ(0.71)`, an angle of 44.8°. The [guide](https://dev.epicgames.com/documentation/en-us/unreal-engine/walkable-slope-in-unreal-engine) says "around 45 degrees".
- `JumpZVelocity` 420 cm/s: a jump of 0.90 m under 9.81 m/s².
- `GravityScale` 1, `MaxWalkSpeed` 600 cm/s, `AirControl` 0.05.
- `Mass` 100 kg, "for when momentum is imparted to it". With `bEnablePhysicsInteraction` it pushes the physics objects it walks into, with `PushForceFactor`.
- The capsule of `ACharacter` has a radius of 34 cm and a half height of 88 cm ([forum post with the constructor](https://forums.unrealengine.com/t/custom-collision-on-character/308895)).

**Godot 4, `CharacterBody3D`.** A body that is "not affected by physics at all, but they affect other physics bodies in their path" ([class reference](https://docs.godotengine.org/en/stable/classes/class_characterbody3d.html)). The game sets `velocity` and calls `move_and_slide()` in `_physics_process`, the fixed tick; the call slides, changes `velocity` by what it hit, and sets `is_on_floor()`. The game adds gravity: the template of a new script does `if not is_on_floor(): velocity += get_gravity() * delta`, with `SPEED = 5.0` and `JUMP_VELOCITY = 4.5`, a jump of 1.03 m ([template](https://raw.githubusercontent.com/godotengine/godot/master/modules/gdscript/editor/script_templates/CharacterBody3D/basic_movement.gd)). Settings:

- `floor_max_angle` 45°.
- `floor_snap_length` 0.1 m; snapping is skipped while the body moves up.
- `floor_stop_on_slope` true, `max_slides` 6, `safe_margin` 0.001 m.

It has no step climbing ([proposal 2751](https://github.com/godotengine/godot-proposals/issues/2751) is open).

**Rapier 0.36, `KinematicCharacterController`** (`src/control/character_controller.rs`, and the [user guide](https://rapier.rs/docs/user_guides/rust/character_controller)). A call: `move_shape(dt, queries, shape, pose, desired_translation, on_hit)` sweeps a shape, slides it along what it hits and returns the translation and a grounded flag. The caller moves the body and adds gravity: "it is up to you to emulate gravity". Settings and defaults:

- `offset`, the gap to keep, 1 % of the height of the shape.
- `max_slope_climb_angle` and `min_slope_slide_angle`, both 45°.
- `snap_to_ground` 20 % of the height.
- `autostep`, off by default, with `max_height`, `min_width` and `include_dynamic_bodies`.

`solve_character_collision_impulses` gives the dynamic bodies that the character hit an impulse from its mass; dynamic bodies are otherwise not pushed, because "the character controller's offset prevents actual contacts from happening".

Two findings in the code of Rapier 0.36 decide part of what follows:

1. Its step climbing moves the character onto the step by at most the rest of the move of the call, and then by the full step height down again when that rest is short. A character that moves 3 cm in a step of 1/60 s never climbs. A test with a capsule of 0.3 m and a step of 0.28 m found this.
2. Its push uses the part of the move that is left after the hit. A character that pushes a box touches it again in each step with little of its move left; a box of 1 kg moved half as fast as the character in a test.

## Options considered

### What the engine offers over Rapier's controller

1. **A thin call.** A function that a game calls in its own system in the fixed step, with Rapier's settings, like `move_shape`. It is the least code. Each game writes gravity, the jump, the ground state and the push, and has to order its system against physics. Nothing in a scene file says that an entity is a character, so the editor cannot show one.
2. **A component with settings and a system in the fixed step.** `CharacterController` holds the settings, the game sets a wanted motion, and a system of `PhysicsPlugin` moves the character before the step of the simulation. The engine owns gravity, the jump, the ground and the push, and a scene file can make a character. bevy_rapier does the same with its `KinematicCharacterController` component. It is more code, and the engine decides behaviours a game may want different.

### How the shape and the body are given

1. **The controller owns its shape.** `CharacterController` has a radius and a height, and the system makes a body and a capsule in Rapier. The editor shows one component. But the body would be outside the systems that make, remove, move and record bodies, so removal, collision groups, sensors and the poses of ADR-0022 would need a second path.
2. **The entity has a body and a collider as any other.** The character is `RigidBodyType::KinematicPositionBased` with a `Collider`, best a capsule, and the controller reads the shape from the collider. Every existing path works: the body is made, removed, recorded for drawing, and the collider has groups and events. A scene file names three components where it could name one.

### Interpolation (ADR-0022)

1. **Move the body before the step.** The system sets where the kinematic body goes in the step, as a game that moves a platform in the fixed step does. The step moves it, `sync_transforms_to_ecs` writes the `Transform`, `record_step_poses` records the two poses, and the renderer draws between them. Nothing new is needed.
2. **Move the body after the step, by putting it there.** The character would be put at its new place, which ADR-0022 draws at once, so a walking character would move in jumps of one step. It would need its own record of poses.

### Who owns gravity, the jump and the velocity

1. **The game, as in Unity, Godot and Rapier.** The game keeps a velocity, adds gravity, starts a jump and passes a displacement. Every game writes the same lines, and a game that writes them in `Update` moves the character unevenly.
2. **The controller, as in Unreal.** The game sets a wanted walking velocity and asks for a jump; the controller keeps the vertical speed, applies `PhysicsConfig::gravity` times its own scale, starts the jump, stops it at a ceiling and ends it on the ground. A game cannot shape a jump with this alone, but it can set the vertical speed that the controller keeps.

### How it pushes dynamic bodies

1. **Not at all, as in Unity and Godot.** The game reads the hits and pushes. A puzzle with boxes then needs code of its own for the main thing that the player does.
2. **Rapier's impulse.** Half speed on a light box, as found above.
3. **An impulse from the wanted velocity and two masses.** Each dynamic body that the move hit gets the impulse that makes its point of contact move away at the velocity of the character, shared by the two masses as in a contact without bounce. The character has a mass, as in Unreal.

### Steps

1. **Rapier's autostep.** It does not climb at the speed of a walk (finding 1).
2. **A step of the engine, as Unreal's `StepUp`.** When a character on the ground is stopped while it walks, it goes up by the step height, forward by its move, and down onto what is there. It is accepted when that ground is walkable and not higher than the step height over the ground the character stood on. The character climbs over the edge of a step in a few steps of the simulation.

## Decision

Option 2 for each question, and option 3 for the push.

- **`CharacterController`** is a component with the settings, read from a scene file under the name `CharacterController`, with a default for each field that is left out. The entity also has `RigidBodyType::KinematicPositionBased` and a `Collider`. A controller on another entity does nothing, with a warning when the component changes.
- **`CharacterMotion`** is what the game asks: `walk`, a velocity in the world whose part along Y is not used, and `jump`, which the next step uses and sets back to `false`. It can be set in any phase.
- **`CharacterState`** is what the step did: `grounded`, `sliding` (on ground too steep to stand on), `ground` (the entity under it), `velocity` (the move divided by the step) and `vertical_speed`, which the game can set.
- The system gives a character without a `CharacterMotion` or a `CharacterState` these components, once. So a character of a scene file falls and stands without code of the game.
- **`move_characters`** runs in `FixedStep` after the forces and before the poses before the step are kept. It calls `move_shape` for sliding along walls and slopes, with Rapier's step and snap off. It snaps and finds the ground itself, with a sweep of the shape and a short ray for the normal of the surface, so that a character on the edge of a step stands on the step. It climbs steps itself (option 2 of *Steps*).
- The collider of a character takes part in pairs with every kind of body, so that a sensor without a body, which counts as fixed, notices it. Rapier leaves kinematic–fixed pairs out by default.
- Up is +Y. The vertical part of `PhysicsConfig::gravity` is used.

The defaults:

| Field | Default | Source |
|---|---|---|
| `max_step_height` | 0.3 m | Unity's manual: 0.1 to 0.4 m for a person of 2 m. Unreal: 0.45 m |
| `max_slope_degrees` | 45 | Godot `floor_max_angle`, Rapier, Unity's example; Unreal 44.8 |
| `snap_to_ground` | 0.3 m | As high as the step: the character goes down any step it climbs without falling. Godot 0.1 m, Rapier 20 % of the height (0.36 m for 1.8 m) |
| `skin` | 0.02 m | Rapier: 1 % of the height, 0.018 m for 1.8 m. Unity: more than 0.01 and 10 % of the radius. Godot 0.001 m |
| `jump_height` | 1.0 m | Unreal 0.90 m, Godot's template 1.03 m |
| `gravity_scale` | 1 | Unreal |
| `mass` | 100 kg | Unreal |

## Consequences

- A game makes a player with three components and sets `CharacterMotion` from its input; it reads `CharacterState`. It writes no system in the fixed step.
- The walking character is drawn between two steps as any body. **Turning the character's `Transform` in `Update` stops that** for the frame: ADR-0022 draws a body whose `Transform` the game changed outside the fixed step at its new place. A first-person game turns a camera under the character, not the character; the capsule does not need to turn. `docs/systems/physics.md` says so.
- Acceleration, braking and control in the air belong to the game: the character walks at the wanted velocity at once, also in the air. Unreal has these in the component, Unity and Godot leave them to the game.
- A pushed box is moved by the momentum of the character's mass in each step it touches the box. The character has no limit of force: it pushes a box of 1000 kg at about half its speed. A limit can be added as a setting later.
- A character steps onto anything up to the step height, dynamic bodies included.
- A character standing on a moving platform is not carried yet. Rapier carries a character on a kinematic body when it moves along it, but no test checks it here, and the demo needs it only in level 3.
- A collider that is made in the same step as the character is not seen by its queries until the step after: Rapier adds it to the tree of the queries in the step.
- The engine owns code for ground, steps and push that Rapier also has. It is tested against the requirements, and Rapier's slide is still used.
- The 2D build has no character controller.

## Not decided here

- Crouching, swimming, flying and ladders.
- Carrying a box: the demo's `Pickup` does it with a ray cast (G4) and game code.
- Moving platforms, as above.
