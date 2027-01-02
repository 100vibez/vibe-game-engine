# Physics

`vibe-physics` wraps the [Rapier](https://rapier.rs/) physics engine. A game adds components to entities, a set of systems copies them into a Rapier world, steps it, and writes the resulting positions back to `Transform`.

This page describes what the crate does today. Every component below has an effect, and a change by the game reaches the simulation in the next step. What is missing is listed in [Not working yet](#not-working-yet).

## Running the simulation

`PhysicsPlugin` is part of `DefaultPlugins`, so `Game` and any app that adds `DefaultPlugins` already have it. The plugin inserts the `PhysicsConfig` and `PhysicsWorld` resources and adds the systems of physics to the phase `FixedStep`. A game adds no system for physics ([REQ-PHYS-001](../requirements/physics/REQ-PHYS-001.md)).

```rust,no_run
use vibe_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_plugin(DefaultPlugins);

    let world = app.world_mut();

    // Ground: a static box, 20 x 1 x 20.
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(10.0, 0.5, 10.0),
    ));

    // A ball that falls onto it.
    world.spawn((
        Transform::from_xyz(0.0, 5.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5).with_restitution(0.6),
        Velocity::default(),
    ));

    app.run();
}
```

This sample simulates the bodies but does not draw them. The `physics-demo` example draws the bodies with its own system in the phase `Draw`.

**The step.** The phase `FixedStep` runs zero or more times in a frame, once for each step of the resource `FixedTime` (1/60 of a second by default). Each run advances the simulation by that step, so a body moves at the same speed at any frame rate ([REQ-PHYS-003](../requirements/physics/REQ-PHYS-003.md)). To change the rate, set the step of `FixedTime`; physics has no step length of its own ([REQ-PHYS-015](../requirements/physics/REQ-PHYS-015.md)). The picture shows a body between its last two steps: see [The drawn pose](#the-drawn-pose).

The plugin runs these systems in this order, in every fixed step:

| System | What it does |
|---|---|
| `sync_removed_bodies` | Removes the Rapier body when `RigidBodyType` is removed, and the collider when `Collider` is removed. A despawned entity loses both. A collider whose body is removed stays where it is, without a body |
| `sync_new_bodies` | Creates a Rapier body for each entity that gained `RigidBodyType`, at the place of the entity in the world and with its `Velocity`. A collider that the entity has already is attached to the body. A changed `RigidBodyType` changes the kind of the body |
| `sync_new_colliders` | Creates a Rapier collider for each entity that gained `Collider`, and updates the collider of an entity whose `Collider` changed. See [Collider](#collider) |
| `sync_body_modifiers` | Writes `GravityScale`, `Damping`, `LockedAxes` and `Ccd` that were added, changed or removed |
| `sync_collision_groups` | Writes `CollisionGroups` that were added, changed or removed |
| `sync_one_way` | 2D only: reads `OneWay` and `PassOneWay` for the step. See [One-way colliders](#one-way-colliders) |
| `sync_changed_transforms` | Moves the body or the collider of an entity whose `Transform` the game changed, and resizes its collider. See [Changes by the game](#changes-by-the-game) |
| `sync_changed_velocities` | Gives a body the `Velocity` that the game changed |
| `apply_forces` | Applies `ExternalForce` and `ExternalImpulse` |
| `move_characters` | Moves each character by its `CharacterMotion`, and writes its `CharacterState`. See [Characters](#characters) |
| `keep_poses_before_step` | Keeps where each body is before the step |
| `physics_step` | Advances the Rapier world by one step, and sends the collision events and `ContactImpact` |
| `sync_transforms_to_ecs` | Writes position and rotation of dynamic and kinematic bodies into `Transform`, when they differ from what it has. For an entity with a parent it writes the pose under that parent. Scale is kept |
| `record_step_poses` | Writes the poses before and after the step into the resource `StepPoses`, for the renderer |
| `sync_velocities_from_rapier` | Writes the velocity of the body into `Velocity`, when it differs from what it has |

**The order within a system.** Each system that writes to Rapier goes over its entities in the order of `Entity`, which is the order in which the game made them: bodies and colliders are removed and created in that order, and the characters move in it. The order in which the ECS keeps the entities does not count, so a component that the physics does not read changes nothing in a step, whenever it is added ([REQ-PHYS-035](../requirements/physics/REQ-PHYS-035.md)). Two runs that make the same entities in the same order give the same steps on one computer; see the requirement for what is not promised.

**The same step on every machine.** Two computers with different processors give the same steps too, bit for bit, when both run the same build of the game, make the same entities in the same order and give them the same inputs in the same steps ([REQ-PHYS-044](../requirements/physics/REQ-PHYS-044.md), [ADR-0215](../decisions/ADR-0215-the-same-step-on-every-machine-by-default.md)). A lap that is driven from recorded inputs is then the same lap on a desktop and on a laptop with another processor. It was tested between x86-64 under Linux and arm64 under macOS, and not on a phone.

This is the feature `same-on-every-machine` of `vibe-engine`, `vibe-physics` and `vibe-physics-2d`, which is on by default. It costs the arithmetic of `glam` its SIMD in the whole game, the renderer included: in the heaviest scene of the benchmark, with 10,000 objects, a frame took 9.95 ms and not 9.77 ms on a desktop. The step of the physics itself takes the same time. A game that does not need equal results on two machines can switch it off:

```toml
[dependencies]
vibe-engine = { version = "0.1", default-features = false, features = [
    "encoder-block-compression",
    "encoder-texture-compressor",
] }
```

What breaks the promise from the side of the game: a sine, a cosine or a power of `f32` on the way to an input of the physics (they come from the library of the machine; the functions of `glam` are safe while the feature is on), a step that follows the time of a frame, and entities that are made in another order.

## The drawn pose

On a display with 144 pictures in a second, most frames have no fixed step in them. If the pose of the last step were drawn, a body would stand still in those frames and jump in the others. So the renderer draws a mix of the poses before and after the last step, `FixedTime::interpolation` of the way from the first to the second. A body with a constant velocity then moves by the same distance in each picture ([REQ-PHYS-003](../requirements/physics/REQ-PHYS-003.md), [ADR-0022](../decisions/ADR-0022-poses-between-two-steps.md)).

- `Transform` and `GlobalTransform` are not changed by this. They are the pose of the simulation, after the last step. The picture is up to one step behind it.
- What is under a body goes with the picture of the body: meshes, lights and cameras. A body that is under another body is drawn between its own poses.
- The rotation takes the short way. The scale is that of the `Transform`.
- A body at rest, or a paused simulation, is drawn at its `Transform` and gives the GPU no work.

**Putting a body somewhere else.** When the game changes the position or the rotation in the `Transform` of a body, and the body is put there, nothing is drawn on the way:

| Where the `Transform` is changed | Dynamic, static, or kinematic by velocity | `KinematicPositionBased` |
|---|---|---|
| In `Update`, or any phase but `FixedStep` | The body is drawn at the new place in the same frame | The body is drawn at the new place in the same frame |
| In `FixedStep` | The body jumps to the new place, in the same frame or in the next step | The body moves there in one step, and is drawn on the way |

So move a platform in `FixedStep`: it goes evenly, and what stands on it is drawn at the same moment of time. Put a kinematic body somewhere else, as when a character starts again, in `Update`. A kinematic body that is moved in each `Update` is drawn at its `Transform`, as any entity without physics.

**A camera that follows a body** can be under the body: it then goes with its picture. A system that moves the camera itself asks `StepPoses` for the pose that is drawn. If it reads the `Transform` of the body, the camera jumps from step to step while the body does not, and the body shakes in the picture.

```rust,no_run
use vibe_engine::core::{Pose, StepPoses};
use vibe_engine::prelude::*;

struct Player;
component!(Player);

fn follow(
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    players: Query<(Entity, &Transform), With<Player>>,
    mut cameras: Query<&mut Transform, (With<Camera>, Without<Player>)>,
) {
    let Some((player, transform)) = players.single() else {
        return;
    };
    let drawn = poses.drawn(player, transform, fixed.interpolation());
    // `None`: the player is drawn where its transform is.
    let place = drawn.unwrap_or(Pose::of(transform)).position;
    for mut camera in &mut cameras {
        camera.position = place + Vec3::new(0.0, 2.0, 6.0);
    }
}
```

`StepPoses::drawn` gives a pose in the world, and `Transform` is one only for an entity without a parent. `SceneRenderer` and `HeadlessRenderer` have no fixed step, and draw every entity at its `Transform`.

## Components

**Place in the world.** A body or a collider with identity local pose is created where its entity is in the world: the `Transform` of the entity and those of its parents are multiplied. An entity without a `Transform` is where its parent is, or at the origin. The pose of a body is written back only to an entity that has a `Transform`.

**From a scene file.** A scene gives an entity `RigidBody` and `Collider` entries, which a game reads as `RigidBodyType` and `Collider` ([Scene Format](../scenes/scene-format.md#physics), [REQ-SCENE-003](../requirements/scene/REQ-SCENE-003.md)). `Velocity`, `GravityScale`, `Damping`, `LockedAxes`, `Ccd`, `CollisionGroups` and `ExternalForce` are entries of their own names; `ExternalImpulse` is not in a scene ([REQ-SCENE-043](../requirements/scene/REQ-SCENE-043.md)).

**Any order.** `RigidBodyType` and `Collider` can be added and removed in any order, in the same frame or in different ones. After the systems ran, an entity with both has a collider attached to its body, an entity with only a `Collider` has a collider without a body, and an entity with neither has nothing in Rapier ([REQ-PHYS-011](../requirements/physics/REQ-PHYS-011.md)).

| Component | Effect today |
|---|---|
| `RigidBodyType` | Creates a body. `Dynamic` (default), `Static`, `KinematicPositionBased` or `KinematicVelocityBased` |
| `Collider` | Creates a collider. See below |
| `Velocity` | The velocity of the body. The simulation writes it after each step. A value that the game sets is the velocity of the body in the next step. A body is created with the `Velocity` of its entity |
| `ExternalImpulse` | `impulse` and `torque_impulse` are applied once, then reset to zero |
| `ExternalForce` | `force` and `torque` are applied in every step while the component has them. The force of one step does not add to the next ([REQ-PHYS-002](../requirements/physics/REQ-PHYS-002.md)) |
| `GravityScale(f32)` | Multiplies gravity for this body. `0.0` switches gravity off for it |
| `Damping { linear, angular }` | Slows the body down, like the resistance of air |
| `LockedAxes` | The body does not move along, or turn about, an axis that is locked. A body that moves on an axis when it is locked stops on it |
| `Ccd` | `Ccd::Enabled` keeps a fast body from passing through a thin collider between two steps |
| `CollisionGroups { memberships, filters }` | Decides which colliders this collider touches. See [Collision groups](#collision-groups) |
| `BodyMass { mass, centre, inertia }` | The body has this mass, centre of mass and inertia, and the density of its collider does not count. See [A mass in numbers](#a-mass-in-numbers). 3D only |

`GravityScale`, `Damping`, `LockedAxes`, `Ccd` and `CollisionGroups` can each be put on the entity before its body exists, with it or later. A change counts from the next step. Removing the component gives the default back: gravity scale 1, no damping, no locked axis, CCD off, every group ([REQ-PHYS-008](../requirements/physics/REQ-PHYS-008.md)).

### Changes by the game

The simulation writes `Transform` and `Velocity` after each step, and the game can write them too. Physics keeps the values it saw or wrote last. A component with other values was changed by the game, and the change reaches Rapier before the next step ([REQ-PHYS-004](../requirements/physics/REQ-PHYS-004.md)).

| The game changes | What happens |
|---|---|
| Position or rotation of `Transform`, body `KinematicPositionBased` | The body moves there during the next step and pushes dynamic bodies in its way |
| Position or rotation of `Transform`, any other body | The body is put at the new pose. A dynamic body keeps its velocity |
| Position or rotation of `Transform`, collider without a body | The collider is put at the new pose |
| Scale of `Transform` | The collider gets the new size |
| `Velocity` | The body gets the velocity. This drives a `KinematicVelocityBased` body |
| `RigidBodyType` | The body that exists changes its kind |

The pose is the place of the entity in the world, so a `Transform` under a parent is read under that parent.

What the game did not change is not written to Rapier, and the simulation does not write a `Transform` or a `Velocity` that has the value already. So a body at rest can sleep, and its components do not count as changed.

A `Velocity` of zero that is added to an entity whose body exists already changes nothing: it is there to be read. Set it again, or to another value, to stop the body.

Not followed: a change of the `Transform` of a parent does not move the body or the collider of a child. Change the `Transform` of the entity itself.

### Collider

| Field | Default | Meaning |
|---|---|---|
| `shape` | Sphere, radius `0.5` | A `ColliderShape` |
| `sensor` | `false` | A sensor does not push other bodies; they pass through it. Set with `.sensor()` |
| `friction` | `0.5` | Set with `.with_friction(f)` |
| `restitution` | `0.0` | Bounciness. Set with `.with_restitution(r)` |
| `density` | `1.0` | The body's mass is computed from this and the shape. Set with `.with_density(d)` |
| `impact_events` | `false` | Whether a contact of this collider that starts with force sends a `ContactImpact`. Set with `.with_impact_events(threshold)` |
| `impact_threshold` | `0.5` | The impulse in N·s above which a contact starts with force. See [Contacts that start with force](#contacts-that-start-with-force) |

| `ColliderShape` | Constructor on `Collider` |
|---|---|
| `Box { half_extents }` | `Collider::cuboid(half_x, half_y, half_z)` |
| `Sphere { radius }` | `Collider::sphere(radius)` |
| `Capsule { half_height, radius }`, along Y | `Collider::capsule(half_height, radius)` |
| `Cylinder { half_height, radius }`, along Y | `Collider::cylinder(half_height, radius)` |
| `Cone { half_height, radius }`, along Y | `Collider::new(shape)` |
| `ConvexHull { points }` | `Collider::new(shape)` |
| `TriMesh { vertices, indices }` | `Collider::new(shape)` |
| `ModelTriMesh(ModelShape)`: the triangles of a model | `Collider::model_trimesh()`. See [Colliders from models](#colliders-from-models) |
| `ModelConvexHull(ModelShape)`: the convex hull of a model | `Collider::model_convex_hull()` |

**Scale.** The shape is multiplied by the scale of the entity in the world, as it is when the collider is created or the `Collider` component changes: a `Collider::cuboid(0.5, 0.5, 0.5)` on an entity with scale `(2, 1, 1)` has half-extents `(1, 0.5, 0.5)`. A sphere, capsule, cylinder or cone whose scale is not the same on every axis becomes a convex shape with flat faces. A later change of the scale of the entity resizes the collider.

**A shape that cannot be built.** A convex hull without three points that span it, or a triangle mesh with no triangle or with an index that names no vertex, gives no collider. A warning in the log names the entity and the shape, once for each change of the component. The body of the entity is created as usual ([REQ-PHYS-012](../requirements/physics/REQ-PHYS-012.md)).

**Changes.** When the `Collider` component changes, the collider in Rapier gets the new shape, local pose, friction, restitution, density, sensor switch and impacts. It stays the same collider, so a contact that exists goes on.

**Local collider pose (3D).** Set `local_position` in metres and `local_rotation_degrees` in XYZ degrees to displace and turn a collider against its entity. Omitted values are zero. The displacement follows the signed scale and the body pose, while shape dimensions use absolute scale before the turn (REQ-PHYS-034). The body origin remains the entity pivot.

**Without a body.** A collider whose entity has no `RigidBodyType` follows the entity transform with its local pose applied.

### Colliders from models

A collider can take its shape from the meshes of a glTF model: the model that the `Mesh` of the entity draws, or a model file of its own ([REQ-PHYS-025](../requirements/physics/REQ-PHYS-025.md), [ADR-0030](../decisions/ADR-0030-colliders-from-models.md)).

```rust,no_run
use vibe_engine::physics::{MeshOfModel, ModelShape};
use vibe_engine::prelude::*;

fn build_level(world: &mut World) {
    // A floor: the triangles of the model that the entity draws.
    world.spawn((
        Transform::default(),
        Mesh::asset("models/floor.glb"),
        RigidBodyType::Static,
        Collider::model_trimesh(),
    ));
    // A crate: the convex hull of the model that it draws.
    world.spawn((
        Transform::from_xyz(0.0, 3.0, 0.0),
        Mesh::asset("models/crate.glb"),
        RigidBodyType::Dynamic,
        Collider::model_convex_hull(),
    ));
    // A rock whose collider is a simpler mesh of another file.
    let simple = MeshOfModel::Name("RockCollision".into());
    let shape = ModelShape::file("models/rocks.glb").with_mesh(simple);
    world.spawn((
        Transform::from_xyz(4.0, 0.0, 0.0),
        Mesh::asset("models/rock.glb"),
        RigidBodyType::Static,
        Collider::new(ColliderShape::ModelTriMesh(shape)),
    ));
}
```

| `ModelShape` field | Meaning |
|---|---|
| `model` | The path of a model file, as `Mesh::asset` names it. `None`: the model that the `Mesh` of the entity draws |
| `mesh` | `MeshOfModel::Index(n)`, the place of the mesh in the file from 0, or `MeshOfModel::Name(name)`. `None`: every mesh that the model places |

- **Triangles or hull.** `ModelTriMesh` is for a body that does not move: a floor, a wall, stairs. Two triangle shapes do not touch each other, so a body that moves takes `ModelConvexHull`. Vertices at the same place are joined, and a body slides over the edges between triangles without bumping, from either side of the surface. A mesh that is closed pushes only to its outer side, so that the end of a wall does not stop a body that has come along the wall; one that is open anywhere, by a missing triangle or a small gap, pushes to both sides. A closed box is therefore solid and not a room: a room has faces that look inward, or walls with a thickness. A file that has every triangle twice, once for each side, leaves it to the order of its triangles which side pushes: write such a mesh with one side ([REQ-PHYS-049](../requirements/physics/REQ-PHYS-049.md)). The part of a triangle that is touched decides which way its contact points: nothing pushes along a wall at a seam of its face, whatever the top of the wall does, and a real edge still pushes what meets it ([REQ-PHYS-047](../requirements/physics/REQ-PHYS-047.md), [ADR-0233](../decisions/ADR-0233-the-touched-part-of-a-triangle-decides-the-direction-of-its-contact.md)).
- **Where.** Each mesh is where the nodes of the file put it, as it is drawn. A mesh that no node places is at the origin of the model. The shape has the scale of the entity, and follows a change of it ([REQ-PHYS-026](../requirements/physics/REQ-PHYS-026.md)).
- **Before the model is loaded** the entity has no collider, and its body is disabled: it stays where it is, and joins the simulation when its collider is made. `ModelColliders::waiting` counts these entities. A body does not wait for the collider of another entity, so a crate above a floor whose collider waits falls through it. A game starts a level when `AssetQueue::is_idle` and `ModelColliders::is_idle`, or keeps `PhysicsConfig::paused` until then ([REQ-PHYS-027](../requirements/physics/REQ-PHYS-027.md)).
- **When no shape can be made**, the entity has no collider, and its body moves as a body without one. A missing model file is logged once, by the loader. A mesh that the model does not have, a mesh without triangles, or an entity that draws no model is logged once for each change of the `Collider`.
- **Cooking.** The shape is cooked on the thread `vibe-colliders` when the model is loaded, so a large mesh does not hold up a frame. The entities with the same model, mesh and kind share one shape ([REQ-PHYS-028](../requirements/physics/REQ-PHYS-028.md)).
- **When the model changes**, by a game or because its file is read again, the colliders get the shape of the new data, and keep that of before until it is cooked. When the model has no data and none can be read, they go ([REQ-PHYS-027](../requirements/physics/REQ-PHYS-027.md), criterion 7).
- **Left out:** convex decomposition, the levels of detail of a mesh, a collision mesh found by its name in the file, options of cooking per collider, animated meshes, and the primitive meshes of the engine.

### Collision groups

Two colliders touch only when each is in a group that the other lets in: the `memberships` of each have a bit in common with the `filters` of the other. An entity without `CollisionGroups` is in every group and lets every group in ([REQ-PHYS-009](../requirements/physics/REQ-PHYS-009.md)).

```rust,ignore
// The player is in group 1 and touches the world (group 3), not its own shots (group 2).
let player = CollisionGroups::new(0b001, 0b100);
let shot_of_player = CollisionGroups::new(0b010, 0b100);
```

A pair that does not touch has no contact and sends no collision event. `ray_cast` and `point_intersections` do not look at the groups; a [query with a filter](#queries) can.

### A mass in numbers

Without `BodyMass` a body takes its mass from the shape and the density of its collider. With it, the body has exactly the mass in kg, the centre of mass in metres in its own frame, and the inertia in kg·m² about its X, Y and Z axis that the component gives ([REQ-PHYS-040](../requirements/physics/REQ-PHYS-040.md)). A vehicle is tuned this way: its mass and the height of its centre of mass are known numbers, and its collider is only a shell.

```rust,no_run
use vibe_engine::physics::BodyMass;
use vibe_engine::prelude::*;

fn spawn_kart(mut commands: Commands) {
    commands.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.8, 0.5, 0.96),
        // 190 kg. The centre of mass is 0.27 m over the origin of the body.
        BodyMass::new(190.0, Vec3::new(90.0, 99.0, 72.0)).with_centre(Vec3::new(0.0, 0.27, 0.0)),
    ));
}
```

When only the mass and the size are known, `BodyMass::of_box(190.0, Vec3::new(1.6, 1.42, 2.1))` gives the inertia of a box of one density.

The component can be put on the entity before its body exists, with it or later. It counts in the step that follows, before the pushes of that step, and removing it gives the mass of the collider back. A scene file and the editor do not know the component yet.

### A push at a point

`ExternalForce` and `ExternalImpulse` push a body at its centre of mass. A push somewhere else also turns the body: a wheel that pushes at the road leans a car in a bend. `PhysicsWorld` gives what this needs, in 3D ([REQ-PHYS-040](../requirements/physics/REQ-PHYS-040.md)):

| Method | Gives |
|---|---|
| `centre_of_mass(entity)` | Where the centre of mass of the body is, in the world |
| `velocity_at_point(entity, point)` | How fast a point that moves with the body moves, in m/s: the speed of the body plus what its turning adds there |
| `apply_impulse_at_point(entity, impulse, point)` | Pushes a dynamic body once, with an impulse in N·s at a point in the world. `false` for any other entity |

`ExternalForce::at_point(force, point, centre_of_mass)` is the force for every step with the torque that it has about the centre of mass.

A system that pushes this way runs in the fixed step, before the systems of the physics, so that the push changes the speed with which the next step starts.

```rust,no_run
use vibe_engine::core::PhysicsSystems;
use vibe_engine::physics::PhysicsWorld;
use vibe_engine::prelude::*;

/// Marks the crates that are pushed.
struct Pushed;
component!(Pushed);

fn push_the_corner(mut physics: ResMut<PhysicsWorld>, crates: Query<Entity, With<Pushed>>) {
    for entity in &crates {
        let Some(centre) = physics.centre_of_mass(entity) else {
            continue;
        };
        physics.apply_impulse_at_point(entity, Vec3::Z * 5.0, centre + Vec3::X * 0.5);
    }
}

fn main() {
    let mut app = App::new();
    app.add_plugin(DefaultPlugins);
    app.add_system_in(Phase::FixedStep, push_the_corner.before(PhysicsSystems::Dim3));
}
```

### Impulses

```rust,no_run
use vibe_engine::prelude::*;

fn jump(keyboard: Res<Keyboard>, mut bodies: Query<&mut ExternalImpulse>) {
    if keyboard.just_pressed(KeyCode::Space) {
        for mut impulse in &mut bodies {
            impulse.impulse = Vec3::new(0.0, 5.0, 0.0);
        }
    }
}
```

The entity needs an `ExternalImpulse` component, for example `ExternalImpulse::default()`.

## Characters

A character is a capsule that walks, climbs steps and slopes, falls and jumps, and pushes the dynamic bodies that it walks into. It is kinematic: forces and other bodies do not move it ([ADR-0025](../decisions/ADR-0025-character-controller.md)). The system `move_characters` moves it in each fixed step, with Rapier's `KinematicCharacterController` for the slide along walls.

A character has three components of physics, and two that the system gives it if it lacks them:

| Component | Who writes it | What it is |
|---|---|---|
| `RigidBodyType::KinematicPositionBased` | The game or the scene | The body. Another kind of body is not moved, and a warning is logged |
| `Collider` | The game or the scene | The shape, best `Collider::capsule`. Its collision groups count |
| `CharacterController` | The game or the scene | The settings, below |
| `CharacterMotion` | The game | `walk`: the velocity in the world with which it walks; the part along Y is not used. `jump`: asks for a jump; the next step jumps when the character stands on the ground and sets it back to `false` |
| `CharacterState` | The system | `grounded`, `sliding` (on ground too steep to stand on), `ground` (the entity under it), `velocity` (of the last step) and `vertical_speed`, which the game can set to throw the character up |

| `CharacterController` field | Default | Meaning |
|---|---|---|
| `max_step_height` | `0.3` | The highest step, in metres, that it climbs while it walks ([REQ-PHYS-021](../requirements/physics/REQ-PHYS-021.md)) |
| `max_slope_degrees` | `45` | The steepest slope that it walks up and stands on. On a steeper one it slides down |
| `snap_to_ground` | `0.3` | How far down, in metres, it follows the ground in a step while it stands on it, as down a slope or a stair ([REQ-PHYS-022](../requirements/physics/REQ-PHYS-022.md)) |
| `skin` | `0.02` | The gap, in metres, that it keeps to what it touches |
| `jump_height` | `1.0` | How high a jump lifts it, in metres |
| `gravity_scale` | `1.0` | Multiplies the gravity of `PhysicsConfig`. Up is +Y |
| `mass` | `100` | The mass, in kilograms, with which it pushes dynamic bodies. `0` pushes nothing ([REQ-PHYS-023](../requirements/physics/REQ-PHYS-023.md)) |

```rust,no_run
use vibe_engine::prelude::*;

struct Player;
component!(Player);

fn spawn_player(world: &mut World) {
    // A capsule 1.8 m tall, with its centre 0.92 m over a floor at height zero.
    world.spawn((
        Player,
        Transform::from_xyz(0.0, 0.92, 0.0),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(0.6, 0.3),
        CharacterController::default(),
    ));
}

fn steer(keyboard: Res<Keyboard>, mut players: Query<&mut CharacterMotion, With<Player>>) {
    for mut motion in &mut players {
        let ahead = if keyboard.pressed(KeyCode::W) { -4.0 } else { 0.0 };
        motion.walk = Vec3::new(0.0, 0.0, ahead);
        if keyboard.just_pressed(KeyCode::Space) {
            motion.jump = true;
        }
    }
}
```

**Standing still.** A character that stands has the same place in every bit from one step to the next, so what hangs on it, as a lamp or the camera, is still too. The system measures how far the ground is by the closest points of the two shapes, not by a cast: a cast of the library is off by a part of a millimetre over a box of a few metres and by centimetres over a floor of 100 m. A character stays where it is while it is within 0.1 mm of its skin over the ground. This holds within about 1 km of the origin of the world, where `f32` numbers themselves are 0.06 mm apart; on level ground only the height counts, on a slope the distance along the ground too. It is tested up to a height of 200 m. For a few grounds the answer of the cast stays, with its error: where the two shapes intersect (a box that is deeper in the ground than its skin), and for a ground of heights or of voxels of the library, which the engine's own `Collider` does not have. A capsule or a ball that is in the ground is out of it after one step, or by a skin in a step when it is deeper than about its radius. A character that is put half a metre deep in a mesh does not come out. On a mesh only the triangles that the character can reach first are measured. Large triangles and boxes are measured as exactly as small ones, also where they are not level; this is tested up to 400 m. A character at a rim has ground until the contact is steeper than 5 %, about 0.4 mm before a capsule has left the edge. At the free edge of a triangle a cylinder is measured less exactly than the other shapes ([ADR-0025](../decisions/ADR-0025-character-controller.md), amendments of 26 December 2026).

A game sets `CharacterMotion` in any phase; the steps read it until it changes. It writes no system in the fixed step, and acceleration, braking and control in the air are its own: the character walks at the wanted velocity at once.

**Turn the camera, not the character.** The character is drawn between two steps as any body. When the game changes the `Transform` of the character outside the fixed step, the character is drawn there at once, and not between its steps, in that frame ([The drawn pose](#the-drawn-pose)). So a first-person game puts the camera under the character and turns the camera; the capsule does not need to turn. The game turns `walk` by the direction of the camera.

**What it touches.** A sensor notices a character, also a sensor without a body: the collider of a character takes part in pairs with every kind of body. A character passes through sensors. A collider made in the same step as the character is seen by it from the next step. A character in a scene file has the entries `RigidBody`, `Collider` and `CharacterController` ([REQ-PHYS-024](../requirements/physics/REQ-PHYS-024.md)).

To carry a 3D character, give a horizontal box platform a `RigidBodyType::KinematicPositionBased` body. Move its `Transform` in `FixedStep` before `PhysicsSystems::Dim3`. Translate it without rotating, at up to 1 m/s. Leave the rider's transform to the controller. Set `walk` relative to the deck in world axes. Zero walk means riding along. A wall can stop the rider while the deck continues. Read `CharacterState::velocity` for the actual world velocity.

A jump leaves the deck before it moves and takes no speed from it. When walking off, the character follows the rim until the shape loses support. A landing starts carry on the following step ([REQ-PHYS-033](../requirements/physics/REQ-PHYS-033.md)).

A character has no limit of force when it pushes, and cannot crouch or swim. `vibe-physics-2d` has the same controller ([A character in 2D](#a-character-in-2d)).

## Vehicles

A `Vehicle` makes a dynamic body stand and drive on wheels ([REQ-PHYS-042](../requirements/physics/REQ-PHYS-042.md), [ADR-0214](../decisions/ADR-0214-a-vehicle-on-wheels-that-are-not-bodies.md)). 3D only. A wheel is not a body: in each fixed step, before the step of the simulation, a ball of the size of the tyre is cast down to find the ground, a spring pushes the body up there, and the tyre pushes it along the ground within its grip. The collider of the body is a shell that does not touch the road.

```rust,no_run
use vibe_engine::physics::{BodyMass, Vehicle, Wheel};
use vibe_engine::prelude::*;

// A kart of 190 kg. The origin of the body is on the road when it stands.
fn spawn_kart(mut commands: Commands) {
    let wheel = |x: f32, z: f32| Wheel {
        centre: Vec3::new(x, 0.3, z), // at rest, in the frame of the body
        radius: 0.3,
        rest_load: 466.0, // N: a quarter of the weight
        spring: 12_000.0, // N/m
        damper: 850.0,    // N·s/m
        droop: 0.035,     // m down from rest
        bump: 0.065,      // m up from rest
        ..Wheel::default()
    };
    commands.spawn((
        Transform::default(),
        RigidBodyType::Dynamic,
        // A shell whose floor is 0.15 m over the road.
        Collider::cuboid(0.8, 0.5, 0.96).with_local_pose(Vec3::new(0.0, 0.65, 0.0), Vec3::ZERO),
        BodyMass::new(190.0, Vec3::new(90.0, 99.0, 72.0)).with_centre(Vec3::new(0.0, 0.27, 0.0)),
        Vehicle {
            // Forward is -Z: front left, front right, rear left, rear right.
            wheels: vec![
                wheel(-0.61, -0.6),
                wheel(0.61, -0.6),
                wheel(-0.63, 0.6),
                wheel(0.63, 0.6),
            ],
            grip: vec![1.55, 0.8], // on SurfaceKind(0) and SurfaceKind(1)
            ..Vehicle::default()
        },
    ));
}
```

| `Wheel` | Meaning |
|---|---|
| `centre`, `radius` | Where the centre of the wheel is at rest, in the frame of the body, and the radius of the tyre, in metres |
| `rest_load` | What the wheel carries when the vehicle stands, in N. With the shares of the weight as rest loads the vehicle stands at rest |
| `spring`, `damper` | In N/m and N·s/m |
| `droop`, `bump` | How far the wheel goes down and up from rest, in metres. Lower than the droop it is in the air. At the end of the bump the body is stopped without a bounce |
| `second_spring`, `second_from` | A second spring, in N/m, that is added from this travel on |
| `peak_slip` | The slip angle, in radians, at which the tyre has its whole grip to the side. `0`: the whole grip at any angle |

| `Vehicle` | Default | Meaning |
|---|---|---|
| `wheels` | none | The wheels |
| `grip` | `[1.0]` | The grip on each `SurfaceKind`, as a part of the load. A kind past the end has the grip of kind 0 ([REQ-PHYS-041](../requirements/physics/REQ-PHYS-041.md)) |
| `sharing` | `InProportion` | What gives way when driving and turning together ask for more than the grip: both by the same part, or `SideFirst { margin }`: turning first, and the drive gets `margin` of what is left |
| `steepest_ground` | `60` | Steeper ground, in degrees from the floor of the body, is a wall and not ground: the tyre passes it and stands on what is under it. For a triangle of a mesh its face decides, and its front must look toward the tyre. Over the last 3 degrees before the limit the load of the wheel falls to nothing, and with it the stop at the end of its bump; what such ground does not carry, the ground under it does, and the wheel reports the one that carries more |
| `most_load_for_grip` | `3` | The most load that counts for the grip, in rest loads |

**What the game asks.** `VehicleDrive` has one `WheelDrive` for each wheel: `steer` in radians (positive turns the wheel to the left), `drive` in N (negative drives back), `brake` in N (it stops the wheel and holds it, and never turns it back) and `grip` (a scale, `1.0`). The steps read it until the game changes it. Which wheels drive, how the brake is split between the axles and how far the wheels steer at a speed are the game's rules: a system of the game writes `VehicleDrive` in `FixedStep`, before `PhysicsSystems::Dim3`.

**What the game reads.** `VehicleState` has one `WheelState` for each wheel: `ground` (the entity it stands on, `None` in the air), `surface`, `travel`, `load`, `forward_force`, `side_force`, `grip_used` (0 to 1; at 1 the tyre slides), `slip` (the slip angle), `speed`, `point`, `normal` and `rolled` (the angle for the picture of the wheel).

**The kind of a surface.** `SurfaceKind(n)` on the entity of a collider says what the ground is; the game gives the numbers their meaning. A collider without it is of kind 0.

**Good to know.**

- A vehicle stands on a slope with its brakes, and across a slope without them.
- A vehicle at rest sleeps and costs nothing. A `drive` that is asked of a wheel wakes it.
- Ground that is made in the same step as the vehicle is found from the next step, as by every cast: make the ground first.
- While a wheel stands on ground the vehicle adds gravity to its body itself, and holds the body with a force against the gravity of the simulation. `ExternalForce` on the same entity still works.
- Ground that can move is pushed back by the wheels.
- A wheel has no spin of its own: wheelspin and a locked wheel are drawn by the game from `grip_used`.
- Not there yet: a bar against leaning between the wheels of an axle, a tyre in the shape of a cylinder, and entries in scene files and the editor.

## Configuration

`PhysicsConfig` is a resource. Systems can change it, and the next step uses the new values.

| Field | Default | Meaning |
|---|---|---|
| `gravity` | `(0, -9.81, 0)` | Gravity vector |
| `solver_iterations` | `4` | More iterations are more accurate and slower |
| `paused` | `false` | Skips the step while `true` |

```rust,no_run
use vibe_engine::prelude::*;

fn toggle_gravity(keyboard: Res<Keyboard>, mut config: ResMut<PhysicsConfig>) {
    if keyboard.just_pressed(KeyCode::G) {
        config.gravity = Vec3::new(0.0, -20.0, 0.0);
    }
}
```

To start with other values, insert the resource, before or after the plugins: `app.insert_resource(PhysicsConfig::new().with_gravity(Vec3::new(0.0, -20.0, 0.0)))`. `PhysicsPluginWithConfig::new(config)` does the same. A plugin does not replace a `PhysicsConfig` or a `PhysicsWorld` that is there: an explicit configuration wins over the default in any order, and of two explicit ones the last wins ([REQ-PHYS-013](../requirements/physics/REQ-PHYS-013.md)).

## Collision events

`physics_step` sends a `CollisionStarted` when two colliders start touching and a `CollisionStopped` when they stop. A system reads them with `EventReader`, in any phase; each reader gets each event once ([REQ-PHYS-014](../requirements/physics/REQ-PHYS-014.md)).

```rust,no_run
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::CollisionStarted;

fn on_contact(mut started: EventReader<CollisionStarted>) {
    for event in started.read() {
        println!("{:?} touches {:?}", event.entity_a, event.entity_b);
    }
}
```

No event is sent for a collider whose entity is gone.

### Contacts that start with force

A collider with `impact_events` makes `physics_step` send a `ContactImpact` when it meets another collider with force: in the step in which the impulse between the two goes above the threshold, after a step in which it was not above it ([REQ-PHYS-032](../requirements/physics/REQ-PHYS-032.md)). Sounds of hits are built on it ([ADR-0124](../decisions/ADR-0124-sounds-of-the-world-made-by-models.md)); damage and breaking can use it too.

```rust,no_run
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::{Collider, ContactImpact};

// A crate of 1 kg that reports hits above 0.5 N·s: a landing at more than about 0.3 m/s.
let crate_collider = Collider::cuboid(0.5, 0.5, 0.5).with_impact_events(0.5);

fn on_impact(mut impacts: EventReader<ContactImpact>) {
    for impact in impacts.read() {
        println!(
            "{:?} hit {:?} at {} with {} N·s, at {} m/s",
            impact.entity_a, impact.entity_b, impact.point, impact.impulse, impact.relative_speed
        );
    }
}
```

| Field | Meaning |
|---|---|
| `entity_a`, `entity_b` | The entities of the two colliders |
| `point` | Where they touch, in the world, after the step: at the contact of the pair that pushed hardest |
| `normal` | The normal at that contact, of length one, from `entity_a` toward `entity_b` |
| `impulse` | The impulse that the two gave each other along their normals in the step, in N·s, summed over all their contacts |
| `relative_speed` | How fast the two surfaces came toward each other at `point` along `normal` before the step, in m/s, with the rotation of each body. Above zero when they came closer |

**What the numbers are.** The impulse is the momentum that the contact took away in the step. A body of mass m that lands at speed v and stops gives m·v plus its weight for the step, m·g·dt: a ball of 0.52 kg that falls 2 m lands at 6.2 m/s and gives 3.34 N·s. Two balls of 1 kg that meet head on at 2 m/s each come together at 4 m/s and give 2 N·s, the momentum of one. A body that bounces gives more, as its momentum turns. The physics tests check the impulse against m·(v + g·dt) within 1 %, and the speed against that of a free fall within 3 %.

**The threshold.** Of two colliders that ask, the lower threshold counts; a collider that does not ask has none. A threshold below zero is zero. A body at rest pushes on what it lies on with m·g·dt in every step (0.16 N·s for 1 kg at 60 steps a second). That push gives no event while it stays above the threshold, but a threshold above it keeps a body that rocks or slides on its support silent too. A pair gives a new event only after a step in which its impulse was at or below the threshold, or in which it did not touch.

**One event a step for a pair.** All contacts of a pair in a step are one event, with the sum of their impulses. A box that lands on an edge, tips and falls flat gives two events: the edge (4.2 N·s for a box of 1 kg whose lowest edge falls 0.85 m, tilted by 0.4 rad), and the face (1.8 N·s), because the edge pushes less than the threshold while the box tips. A pair that slides or rolls gives no event while its impulse stays above the threshold.

A sensor gives no event. The library reports the force of a pair after its solver; the engine asks it only for colliders with `impact_events`, and keeps the velocities of the bodies that are awake before the step while any collider asks.

## Queries

`PhysicsWorld` is a resource. It is exported as `vibe_engine::advanced::PhysicsWorld`, and a system reads it with `Res<PhysicsWorld>`.

```rust,no_run
use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::physics::QueryFilter;
use vibe_engine::prelude::*;

struct Player;
component!(Player);

fn ground_under_player(physics: Res<PhysicsWorld>, players: Query<(Entity, &Transform), With<Player>>) {
    for (player, transform) in &players {
        // Not the player itself, and not the trigger of a door.
        let filter = QueryFilter::new().excluding(player).without_sensors();
        let origin = transform.position;
        if let Some(hit) = physics.ray_cast_filtered(origin, Vec3::NEG_Y, 2.0, true, &filter) {
            println!("{:?} is {} below, facing {:?}", hit.entity, hit.distance, hit.normal);
        }
    }
}
```

| Method | Returns |
|---|---|
| `ray_cast(origin, direction, max_distance, solid)` | The first `RayHit` on the ray, of any collider ([REQ-PHYS-016](../requirements/physics/REQ-PHYS-016.md)) |
| `ray_cast_filtered(origin, direction, max_distance, solid, &filter)` | The same, among the colliders that the filter lets the ray meet ([REQ-PHYS-017](../requirements/physics/REQ-PHYS-017.md)) |
| `shape_cast(&shape, position, rotation, direction, max_distance, &filter)` | The first `ShapeHit` of a `ColliderShape` moved in a straight line ([REQ-PHYS-018](../requirements/physics/REQ-PHYS-018.md)) |
| `point_intersections(point)` | Every entity whose collider contains the point |
| `body_handle(entity)`, `collider_handle(entity)` | The Rapier handle of an entity |
| `body_entity(handle)`, `collider_entity(handle)` | The entity of a Rapier handle |
| `bodies()`, `bodies_mut()`, `colliders()`, `colliders_mut()` | The Rapier sets, for direct access |

A `RayHit` has the `entity`, the `point`, the `distance` from the origin and the `normal` of the surface, pointing out of the collider. A `ShapeHit` has the `entity`, the `distance` that the shape moved before it touched (the time of impact at a speed of one), and the `point` and `normal` on the collider it touched.

Distances are in world units; the length of `direction` does not matter, and a zero direction gives no hit. With `solid` set, a ray that starts inside a shape hits it at distance 0 with a zero normal; without, it hits the surface on its way out. A shape that starts touching or overlapping a collider hits it at distance 0.

When a cast begins in several triangles of one mesh or one ground of heights, as a ball in the corner of a floor and a wall, the hit is that of the triangle nearest to the middle of the shape. The comparison is exact: it is not rounded, so how a surface is cut into triangles, how thin they are, which corner is written first and the winding make no difference ([REQ-PHYS-018](../requirements/physics/REQ-PHYS-018.md)). Three things are still decided in another way:

- **Two surfaces that are exactly as near**: the triangle that comes first in the mesh is kept. In the middle between a floor and a wall, the order of the faces in the file decides.
- **Where the shape is**: its place is rounded to the numbers of an `f32`, in the frame of the mesh. Far from the origin these steps are larger, and a ball that should be a little nearer to the wall can be a step nearer to the floor.
- **Whether a triangle is touched, and the normal**: these come from the cast against that one triangle, with the accuracy given below. A ball whose middle lies in the face itself has no side to be pushed to: there the winding of the triangle decides whether the normal points up or down.

The exact comparison is slow, so each distance is first found in 64 bits, as two numbers that it lies between, and only triangles that these leave open are compared exactly. That the distance does lie between them does not rest on how well the numbers were rounded:

1. **No more than:** the distance to a triangle is the least of the distances to its places, so the distance to any place of it is an upper bound. The place that is used is always one of the triangle: on a side, a part of the way from one corner to the other that is held from 0 to 1; on the face, a mean of the corners with no share below zero. Rounding only names another such place.
2. **No less than:** along any direction, every place of a triangle is at least as far as the corner that is the least far, because it is a mean of the corners. So that corner gives a lower bound for every direction. Rounding only takes another direction, and what that gives is a lower bound too.
3. **The lengths themselves are rounded:** these errors are counted step by step, against the lengths of all the places that take part and not against what is left when they cancel out, and both numbers are moved outward by more than their sum. A direction without a length counts for nothing, and then the lower bound is zero.
4. **Lengths near zero:** where the shape's middle lies almost in the triangle, the squares can be too small for a number of 64 bits, and a length is then off by more than a part of itself, or measured as zero. The upper number still holds: what is lost is less than 2^-536 m, and it was moved outward by more than 2^-200 m. The lower number is zero there: it could only be more if every corner lay along the direction by more than it was moved, and then their mean would too, but the direction is that mean and is far shorter.

So a thin, tiny or huge triangle can cost one more exact comparison, and cannot hide a nearer one.

A shape cast gives the distance to 1 mm, for casts of up to 400 m, near the origin of the world, unless it nearly goes along a round side or the top of a cylinder or a hull (see Limits). Farther out the steps of an `f32` add to that: 0.06 mm at 1 km. The largest errors measured, over casts of a ball, a capsule, a box and a cylinder, up to 45° from the normal of the surface:

| Collider | Cast of 1 to 400 m | Cast of 7 cm of a character |
|---|---|---|
| Box, 4 m to 1 km | 0.02 mm | 0.01 mm |
| Mesh of triangles, 4 m to 1 km | 0.04 mm | 0.01 mm |
| Ball, 0.8 m to 1 km across | 0.02 mm | 0.01 mm, from 2 m |
| Capsule, 2 to 100 m across | 0.02 mm | 0.01 mm |
| Cylinder, 2 to 100 m across | 0.05 mm | 0.04 mm |
| Convex hull, 2 to 100 m across | 0.02 mm | 0.01 mm |
| Cone, 2 to 50 m across, a ball onto its side | 0.02 mm | not measured |

On a cylinder or a cone of 1 km a cast stops up to 0.3 mm from the surface.

**Cost.** In a release build a cast that hits takes 0.07 to 0.7 µs on flat sides and up to 1.8 µs on the round side of a cylinder. A box or a cylinder that is cast onto a cylinder or a hull takes up to about a third longer than with the collision library, and a ball onto a ball about ten times as long, at most 0.3 µs. Every other cast is faster, but for some of a ball or a capsule onto the round side of a cylinder, which take up to 1.2 times as long. In a test build casts onto round sides and tops are up to 2.6 times as slow as with the library. A step with characters is not slower on any ground that was measured.

Timed on an Apple M5 on 26 December 2026, with nothing being built and a load of 2.3 to 2.5 from other programs, one of which kept a core busy. The colliders are 0.8 to 100 m large, boxes and meshes 4 m to 1 km. The shapes are a ball, a capsule, a box and a cylinder.

In a release build:

| Collider | Library alone | Now | Times as long: a ball, a capsule | Times as long: a box, a cylinder |
|---|---|---|---|---|
| Box | 0.32 to 0.74 µs | 0.07 to 0.17 µs | 0.16 to 0.21 | 0.31 to 0.45 |
| Mesh of two triangles | 0.46 to 1.43 µs | 0.15 to 0.55 µs | 0.20 to 0.32 | 0.42 to 0.69 |
| Cylinder or convex hull, its flat top | 0.32 to 0.93 µs | 0.27 to 0.64 µs | 0.38 to 0.54 | 1.05 to 1.31 |
| Capsule, its round side | 1.17 to 1.39 µs | 0.21 to 0.91 µs | 0.17 to 0.22 | 0.23 to 0.71 |
| Cylinder, its round side | 1.03 to 1.50 µs | 0.76 to 1.76 µs | 0.65 to 1.16 | 1.16 to 1.34 |
| Ball, a ball onto it | 0.01 to 0.03 µs | 0.11 to 0.29 µs | 9 to 10 | - |
| Ball, another shape onto it | 1.49 to 2.22 µs | 0.20 to 0.49 µs | 0.09 to 0.16 | 0.10 to 0.28 |

In a test build (`cargo test`, `cargo run`), which compiles the engine with `opt-level` 1 and the library with 2:

| Collider | Library alone | Now | Times as long: a ball, a capsule | Times as long: a box, a cylinder |
|---|---|---|---|---|
| Box | 0.33 to 0.82 µs | 0.12 to 0.23 µs | 0.24 to 0.28 | 0.46 to 0.58 |
| Mesh of two triangles | 0.47 to 1.60 µs | 0.28 to 1.06 µs | 0.36 to 0.52 | 0.65 to 1.29 |
| Cylinder or convex hull, its flat top | 0.33 to 1.08 µs | 0.48 to 1.14 µs | 0.55 to 0.94 | 1.73 to 2.24 |
| Capsule, its round side | 1.23 to 1.59 µs | 0.38 to 1.72 µs | 0.30 to 0.33 | 0.39 to 1.26 |
| Cylinder, its round side | 1.08 to 1.70 µs | 1.58 to 3.33 µs | 1.11 to 2.30 | 2.15 to 2.61 |
| Ball, a ball onto it | 0.01 µs | 0.23 to 0.25 µs | 23 to 24 | - |
| Ball, another shape onto it | 1.62 to 2.51 µs | 0.33 to 0.83 µs | 0.14 to 0.23 | 0.16 to 0.44 |

**Limits.** A shape that starts deep in a collider, and a mesh that is cast, get the answer of the collision library, which can be off by centimetres on large colliders. A shape that is deep in a cylinder of 100 m and moves out of it is sometimes stopped where nothing is in its way ([issue #1497](https://github.com/100vibez/vibe-game-engine/issues/1497)).

On a round side and on the top of a cylinder or a hull a cast stops within a tolerance before the surface: 0.03 mm on colliders of up to 100 m, and 0.3 mm on a cylinder or a cone of 1 km. It goes past the surface by no more than the rounding of the points of the collider: 0.003 mm at 100 m and 0.03 mm at 1 km. Along the way both are divided by the sine of the angle between the way and the surface. On a cylinder of 100 m a cast so ends up to 1.5 mm early at 1° to the surface and 13 mm at 0.1° ([issue #1518](https://github.com/100vibez/vibe-game-engine/issues/1518)). On its round side it can end late, by up to 0.1 mm at 1° and 1.6 mm at 0.1°. On boxes and meshes the angle does not matter.

A shape that starts nearer to a mesh than the distance it is to keep, and slides on, is stopped at the edge of the next triangle with a normal that leans: with 2 cm to keep, a box or a cylinder that is 0.01 mm too near by 1.9°, and 0.1 mm too near by 5.8° ([issue #1520](https://github.com/100vibez/vibe-game-engine/issues/1520)). The character system keeps its distance closely enough near the origin. At 1 km from it the steps of a place are 0.06 mm.

A `QueryFilter` says what a query passes through. The default passes through nothing, so `ray_cast` is `ray_cast_filtered` with `QueryFilter::default()`.

| Filter | Passes through |
|---|---|
| `with_mask(mask)` | Colliders whose `CollisionGroups::memberships` has no bit of the mask. An entity without `CollisionGroups` is in every group |
| `excluding(entity)` | The collider of the entity. Call it once for each entity |
| `without_sensors()` | Sensors |

The queries walk the tree of bounding boxes that Rapier keeps for its broad phase, so they test only the colliders near their path. Among 10 000 colliders a ray cast tests the one under it and takes about 0.1 µs on an Apple M5; the loop over every collider that it used before took 42 µs ([REQ-PHYS-019](../requirements/physics/REQ-PHYS-019.md)). A query sees the colliders as the physics systems last wrote them in `FixedStep`. While `paused` is set, `physics_step` still brings the tree up to date, so a query finds what was added or moved during the pause.

The Rapier types are re-exported as `vibe_engine::physics::advanced::rapier3d`, for what the components do not cover. To set a velocity or move a kinematic body, change `Velocity` or `Transform` ([Changes by the game](#changes-by-the-game)).

## Physics in 2D

`vibe-physics-2d` is the same source as `vibe-physics`, built for two dimensions with `rapier2d` ([ADR-0079](../decisions/ADR-0079-physics-in-2d-beside-3d.md)). The two crates have no features: every build of the workspace builds and tests both, and a game can have both.

Its types have the names of the 3D ones and are told apart by the crate: `vibe_physics_2d::Collider` is a component of its own, and a body is simulated by the crate whose `RigidBodyType` it has. What differs:

| Type | In 2D |
|---|---|
| `Collider`, `ColliderShape` | `Box` (half extents x and y), `Circle`, `Capsule` (along y), `ConvexPolygon`, `Segment`, `Segments`, `Triangle`. A `ConvexPolygon` of fewer than three points, or of points on one line, gives no collider and a warning, as in [Collider](#collider) |
| `Velocity`, `ExternalForce`, `ExternalImpulse` | A `Vec2` and an angle in radians, or radians per second, about z |
| `LockedAxes` | `translation_x`, `translation_y`, `rotation` |
| `PhysicsConfig` | `gravity` is a `Vec2`, (0, -9.81) by default |
| `RayHit`, `ShapeHit`, the queries | Points and directions are `Vec2`. A shape that is cast is turned by an angle |
| `CharacterMotion::walk`, `CharacterState::velocity` | A `Vec2`. `CharacterMotion` also has `drop` ([One-way colliders](#one-way-colliders)) |
| `ContactImpact` | `point` and `normal` are `Vec2`; the impulse is in N·s for the masses of `density` in kg/m² |

The simulation is in the plane z = 0 of each entity: a body is made from x, y and the angle about z of the entity in the world, and the write-back sets x and y of `Transform`, and its rotation to that angle about z, and keeps z and the scale. So the depth of a sprite stays what the game gave it. There are no shapes from models in 2D.

A game that mixes 2D and 3D adds both plugins:

```rust,ignore
use vibe_engine::core::{App, Transform};
use vibe_engine::physics::{Collider, PhysicsPlugin, RigidBodyType};

let mut app = App::new();
app.add_plugin(PhysicsPlugin)
    .add_plugin(vibe_physics_2d::PhysicsPlugin);
let world = app.world_mut();
// A ball in the 3D scene, and a coin in the plane of the play.
world.spawn((
    Transform::from_xyz(0.0, 3.0, -10.0),
    RigidBodyType::Dynamic,
    Collider::sphere(0.5),
));
world.spawn((
    Transform::from_xyz(0.0, 3.0, 0.0),
    vibe_physics_2d::RigidBodyType::Dynamic,
    vibe_physics_2d::Collider::circle(0.25),
));
```

Each crate has its own `PhysicsWorld` and its own collision events, and each records its bodies in `StepPoses`. A body of one crate does not touch a body of the other.

The systems of each crate are in a group of `vibe_core::PhysicsSystems`: `Dim3` for `vibe-physics`, `Dim2` for `vibe-physics-2d`. Both write `Transform` and `StepPoses`, so the systems of 2D run after those of 3D in each fixed step, whichever plugin is added first. A system of `FixedStep` that reads what a step gave states `.after(PhysicsSystems::Dim3)` or `.after(PhysicsSystems::Dim2)` ([ADR-0105](../decisions/ADR-0105-the-order-of-physics-in-2d-and-3d.md)).

`vibe-engine` does not re-export the 2D crate, so a game that does not use it does not build `rapier2d`. A game that wants it depends on `vibe-physics-2d`. The tests are in `crates/vibe-physics-2d/src/tests/` ([REQ-PHYS-007](../requirements/physics/REQ-PHYS-007.md)).

The example `examples/platformer` is a small game with it: a [character](#a-character-in-2d) that runs and jumps on the colliders of a tile map, and drops through its planks, which are solid only from above.

**In a scene file and the editor.** A game with the feature `physics-2d` of `vibe-engine` that calls `Game::register_physics_2d()` reads the 2D components from its scenes, each under the name of its 3D form with `2d` at the end: `RigidBody2d`, `Collider2d`, `CharacterController2d`, `Velocity2d`, `GravityScale2d`, `Damping2d`, `LockedAxes2d`, `Ccd2d`, `CollisionGroups2d` and `ExternalForce2d`; `OneWay`, `PassOneWay` and `TileColliders`, which have no 3D form, keep their names ([ADR-0112](../decisions/ADR-0112-physics-in-2d-in-scene-files.md), [ADR-0116](../decisions/ADR-0116-the-2d-character-and-one-way-colliders-in-scenes-and-the-editor.md)). The editor offers them in Add Component, as "Collider 2D" and so on, and shows an entity with a `Collider2d` or a `CharacterController2d` in the Hierarchy and the Viewport as one with the 3D component. The registry of a 3D game stays without them. A 2D body of a scene has the transform of any entity, turned about z only ([Scene Format](../scenes/scene-format.md#transform)). [Scene Format](../scenes/scene-format.md#physics-in-2d) has the data of each.

```json
"RigidBody2d": "Dynamic",
"Collider2d": { "shape": { "Circle": { "radius": 0.25 } } }
```

### A character in 2D

The [character controller](#characters) is in the 2D crate too, the same code built for 2D ([REQ-PHYS-030](../requirements/physics/REQ-PHYS-030.md), [ADR-0113](../decisions/ADR-0113-a-character-and-one-way-colliders-in-2d.md)). A character is an entity with `RigidBodyType::KinematicPositionBased`, a `Collider` (a capsule or a box) and a `CharacterController`. The game sets `CharacterMotion` and reads `CharacterState`; it walks, climbs steps and slopes, falls, jumps, follows the ground down and pushes dynamic bodies by the rules of 3D. Up is +Y; `walk` is a `Vec2` whose part along Y is not used.

```rust,ignore
use vibe_engine::prelude::*;
use vibe_physics_2d::{CharacterController, CharacterMotion, CharacterState, Collider, RigidBodyType};

fn spawn_player(mut commands: Commands) {
    commands.spawn((
        Transform::from_xyz(2.0, 3.0, 0.0),
        RigidBodyType::KinematicPositionBased,
        Collider::cuboid(0.3125, 0.4375),
        // Tiles of 1: steps, snap, skin and jump in tiles, not in metres.
        CharacterController {
            max_step_height: 0.25,
            snap_to_ground: 0.25,
            skin: 0.01,
            jump_height: 3.0,
            ..CharacterController::default()
        },
    ));
}

fn steer(keyboard: Res<Keyboard>, mut players: Query<(&mut CharacterMotion, &CharacterState)>) {
    for (mut motion, state) in &mut players {
        let right = f32::from(u8::from(keyboard.pressed(KeyCode::ArrowRight)));
        let left = f32::from(u8::from(keyboard.pressed(KeyCode::ArrowLeft)));
        motion.walk = Vec2::new(6.0 * (right - left), 0.0);
        // A jump is used when the character stands; the state says whether it does.
        if state.grounded && keyboard.just_pressed(KeyCode::Space) {
            motion.jump = true;
        }
    }
}
```

The defaults of `CharacterController` are in metres, for a person of 1.8 m (ADR-0025). A game with other units sets the step height, the snap, the skin and the jump height to its scale. As in 3D, the character walks at the speed it is given at once, also in the air. In 2D a moving platform does not carry the character.

### One-way colliders

Use the [2D physics dependencies](#colliders-from-tile-maps) below. Add `spawn_platform` as a startup system to create the platform once.

A collider with `OneWay` is solid from one side only ([REQ-PHYS-031](../requirements/physics/REQ-PHYS-031.md), [ADR-0113](../decisions/ADR-0113-a-character-and-one-way-colliders-in-2d.md)): a platform that a character jumps through from below and stands on from above.

```rust,ignore
use vibe_engine::prelude::*;
use vibe_physics_2d::{Collider, OneWay, RigidBodyType};

fn spawn_platform(mut commands: Commands) {
    commands.spawn((
        Transform::from_xyz(4.0, 3.0, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(2.0, 0.125),
        // The solid side is the side of +Y of the entity: what is over it stands on it.
        OneWay::default(),
    ));
}
```

The rule is the same for dynamic bodies and characters: the collider holds a body that is wholly on the side that `OneWay::normal` points to, within 1 cm; from below, from the side, or partly in it, the body passes through. The normal is in the frame of the entity and turns with it, so `OneWay::new(Vec2::X)` is a wall that holds what comes from the right. Any shape can be one-way, also `Segments`. A body that falls fast onto a one-way collider is held as by any fixed collider, and one that rises fast through it is not slowed.

To drop through a platform:

- A character asks for `CharacterMotion::drop`. The next step uses it, as `jump`: when the character stands on one-way ground it falls through it, and `drop` is set back to `false` either way.
- Any body or character with `PassOneWay` is held by no one-way collider. When the game removes it, a body that is partly in a one-way collider goes on through it.

`TileColliders::default().one_way()` makes a layer of platforms: its colliders are only the upper edges of its solid tiles, each with `OneWay`. The planks of `examples/platformer` are such a layer; its character asks for `drop` when the jump key is pressed with the down key held, and for `jump` as well, which it makes on solid ground.

Ray and shape casts of `PhysicsWorld` hit one-way colliders from every side.

### Colliders from tile maps

`TileColliders` makes every tile of the [tile layer](../rendering/tile-maps.md) of its entity solid ([REQ-PHYS-029](../requirements/physics/REQ-PHYS-029.md), [ADR-0108](../decisions/ADR-0108-colliders-from-tiles.md)). It is in `vibe-engine` behind the feature `physics-2d`, so that a game without it does not build `rapier2d`:

Use these dependency entries in the [Quick Start package](../getting-started/quick-start.md#a-scene-in-code) beside the engine checkout. Replace the existing `vibe-engine` line.

```toml
[dependencies]
vibe-engine = { path = "../vibe-game-engine/crates/vibe-engine", features = ["physics-2d"] }
vibe-physics-2d = { path = "../vibe-game-engine/crates/vibe-physics-2d" }
```

```rust,ignore
use vibe_engine::prelude::*;
use vibe_engine::{TileColliders, TileCollidersPlugin};

struct Level;

impl Plugin for Level {
    fn build(&self, app: &mut App) {
        app.add_startup_system(spawn_ground);
    }
}

fn main() {
    Game::new()
        .plugin(vibe_physics_2d::PhysicsPlugin)
        .plugin(TileCollidersPlugin)
        .plugin(Level)
        .run();
}

fn spawn_ground(mut commands: Commands) {
    commands.spawn((
        Transform::from_xyz(0.0, 20.0, -2.0),
        TileLayer::new("levels/ground.vtiles", "sprites/tiles.vsheet"),
        // Nothing rubs: a character runs as fast as the game says.
        TileColliders::default().with_friction(0.0),
    ));
}
```

The colliders are the outline of the solid tiles, in straight pieces as long as the outline goes straight: a floor of 90 tiles is one piece, the edge of a platform of 4 tiles is four. A body that slides along a floor or a wall meets no seam between two colliders, where a box for each tile stops it dead at 15 units a second and more ([ADR-0108](../decisions/ADR-0108-colliders-from-tiles.md) has the numbers). Each line of the grid that has pieces is one static collider with a `ColliderShape::Segments` of them: an entity of its own, a child of the layer, with no body. A map of 256 × 256 tiles has at most 514 of them.

| When | What is made |
|---|---|
| The tiles of the layer are loaded | All colliders, in that frame. They are in the simulation from the next step |
| The game makes a tile empty or solid with `set_tile` | The colliders of the four lines of the grid around the tile, in that frame, in the simulation from the next step; the others stay. A tile that changes to another cell changes nothing |
| The file of the tiles, `tile_size`, `friction` or the `Transform` of the layer change | All colliders again |
| The layer loses `TileColliders`, or is removed | None: its colliders are removed |

A scene file gives a layer the component as `"TileColliders": { "friction": 0.0 }`, as the ground of `examples/platformer/assets/level.vscene` has it (its planks add `"one_way": true`), when the game calls `Game::register_physics_2d()`; the game adds the plugins in code.

All tiles of a layer are solid. A level whose solid tiles and other tiles mix is two layers, one with `TileColliders` and one without, as the ground and the plants of `examples/platformer` are. The colliders are segments, so a body that is put inside the solid tiles is not pushed out of them; one that is partly inside is pushed out to the nearer side.

On one development machine, in a test build, a map of 256 × 256 tiles takes 2 to 4 ms in the frame in which its colliders are made and up to 10 ms in the next, in which the physics takes them; a frame in which one tile changes, with its step, about 0.2 ms ([REQ-PHYS-029](../requirements/physics/REQ-PHYS-029.md), ADR-0108).

`ColliderShape::Segments { segments }` can be used for other outlines too: one collider of several segments, each from one point to another. With no segments it gives no collider and a warning.

## Not working yet

- **A contact that lasts has no event of its own.** Sliding and rolling, with their speed, are not reported; `ContactImpact` is sent when a contact starts with force.
- **A body or a collider does not follow the parent of its entity.** A changed `Transform` of a parent moves the picture of a child, not its body or its collider.
- **One-way colliders are in 2D only.**
- **There are no joints.**
- **`point_intersections` takes no filter**, and there is no query for every collider on a ray or in a shape.
