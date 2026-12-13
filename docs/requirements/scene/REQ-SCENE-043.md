# REQ-SCENE-043: The physics components that set how a body moves and what it touches are read from a scene file

| Field | Value |
|---|---|
| ID | REQ-SCENE-043 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
| Source | Issue #601, found while building the courtyard of the demo (#599, tracker #558) |
| Crates | `vibe-engine` |

## Requirement

The registry of the engine (`vibe_engine::component_registry`) SHALL give an entity of a scene file the `vibe-physics` components `Velocity`, `GravityScale`, `Damping`, `LockedAxes`, `Ccd`, `CollisionGroups` and `ExternalForce`, each from an entry of the same name, with the default of `vibe-physics` for each field that an entry leaves out.

## Rationale

A scene could give an entity only `RigidBody`, `Collider` and `CharacterController` (REQ-SCENE-003, REQ-PHYS-024). The rest of what a level says about a body could not be written: a body that starts moving, a light crate with damping, a door that turns about one axis only, a fast ball with continuous collision detection, and the groups of collision of a level, which say what the player and a thrown thing touch. The demo gives its box a `Velocity`, a `GravityScale` and `CollisionGroups`, and its player `CollisionGroups`, in code, to every entity with a component of the game (`set_up_players` and `set_up_pickups` in `demo/game/src/player.rs`). A level made in the editor cannot say any of it.

## Acceptance criteria

1. A scene file with an entity that has `Velocity`, `GravityScale`, `Damping`, `LockedAxes`, `Ccd`, `CollisionGroups` and `ExternalForce` spawns without a warning, and the entity has each component with the values of the file.
2. A field that an entry of `Velocity`, `Damping`, `LockedAxes`, `CollisionGroups` or `ExternalForce` leaves out has the default of the `vibe-physics` type. An entry `{}` is the default of the type.
3. A scene that is written as JSON and read again gives the same components. A scene into which the components of the spawned entity are written gives the same components again.
4. Each of the seven has a binary encoding, and a runtime scene gives the same world as its text scene (REQ-SCENE-028), with none of them carried as text.
5. `ExternalImpulse` is not registered: an entry of that name is the warning of a name that no type has, and the rest of the entity is spawned.
6. In a `Game`, a dynamic body whose scene gives it a `Velocity` and a `GravityScale` of 0 moves with that velocity from its first step, within 0.1 m after 1 s.

## Verification

Tests named `req_scene_043_*` in `crates/vibe-engine/tests/body_settings_scene.rs`. The writers of the comparison of REQ-SCENE-028 (`crates/vibe-engine/tests/both_ways/mod.rs`) know the seven names, so every scene file of the repository that uses them is compared both ways too.

| Criterion | Test |
|---|---|
| 1 | `req_scene_043_the_components_of_a_scene_file_have_its_values` |
| 2 | `req_scene_043_the_components_of_a_scene_file_have_its_values`, `req_scene_043_a_struct_without_fields_is_the_default_of_the_physics_crate` |
| 3 | `req_scene_043_the_components_round_trip_on_save` |
| 4 | `req_scene_043_the_components_go_through_a_runtime_scene` |
| 5 | `req_scene_043_an_impulse_in_a_scene_is_a_name_that_is_not_registered` |
| 6 | `req_scene_043_a_body_of_a_game_moves_as_its_scene_says` |

## Notes

**Which components.** A component is in a scene when it is data that the author of a level sets and that stays true until the game changes it. The physics systems read each of the seven when the body is created, and a change later (REQ-PHYS-004, REQ-PHYS-008), so a value from a scene acts as a value from code does. The commercial engines store the same things with a body: Godot keeps the velocities, the gravity scale, the damping, the locks of the axes, continuous collision detection, the layer and mask of collision, and a constant force and torque as properties of `RigidBody3D` in its scene files; Unity keeps the damping, the constraints, the mode of collision detection and the layer, and has a `ConstantForce` component; Unreal keeps the damping, the locks, CCD and the channels of collision on the body.

| Component | In a scene | Why |
|---|---|---|
| `Velocity` | Yes | The velocity that a body starts with. The simulation writes it after each step, but the editor saves the scene document and not a running world, so what the simulation writes is not saved. Godot stores it; Unity and Unreal set it in code |
| `GravityScale` | Yes | Written as a number, `"GravityScale": 0.5`. It has no fields, so nothing is left out |
| `Damping` | Yes | |
| `LockedAxes` | Yes | |
| `Ccd` | Yes | Written `"Disabled"` or `"Enabled"` |
| `CollisionGroups` | Yes | `memberships` and `filters` are numbers of 32 bits; a mask that is left out is every group |
| `ExternalForce` | Yes | A force that stays until it is removed, as wind or a balloon. Godot's `constant_force` and Unity's `ConstantForce` are the same |
| `ExternalImpulse` | No | It is applied in one step and then set to zero, so a scene would save zero. A body that starts moving has a `Velocity`, which does not depend on the mass of the body. No engine of the three stores an impulse; each applies it by a call |
| `CharacterMotion`, `CharacterState` | No | What a character is asked to do in this step, and what it did: state of each frame, written by the game and the controller |

Mass, friction and bounce are fields of `Collider` (`density`, `friction`, `restitution`), which a scene has since REQ-SCENE-003.

**Names.** Each name is the name of the type. `RigidBody` is the one physics name that differs from its type (`RigidBodyType`), which REQ-SCENE-003 decided.

**Not part of this requirement.** The editor offering the seven in its Inspector is issue #573. The demo sets them in code still; writing them in the courtyard scene is work of the demo.
