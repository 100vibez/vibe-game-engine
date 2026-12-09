# Physics

`vibe-physics` wraps the [Rapier](https://rapier.rs/) physics engine. A game adds components to entities, a set of systems copies them into a Rapier world, steps it, and writes the resulting positions back to `Transform`.

This page describes what the crate does today. The integration is incomplete: several components have no effect, and a component is read only when its body is made. Read [Not working yet](#not-working-yet) before relying on it.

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

**The step.** The phase `FixedStep` runs zero or more times in a frame, once for each step of the resource `FixedTime` (1/60 of a second by default). Each run advances the simulation by that step, so a body moves at the same speed at any frame rate ([REQ-PHYS-003](../requirements/physics/REQ-PHYS-003.md)). To change the rate, set the step of `FixedTime`; physics has no step length of its own ([REQ-PHYS-015](../requirements/physics/REQ-PHYS-015.md)). The drawn pose is that of the last step: it is not interpolated between two steps yet.

The plugin runs these systems in this order, in every fixed step:

| System | What it does |
|---|---|
| `sync_removed_bodies` | Removes the Rapier body when `RigidBodyType` is removed, and the collider when `Collider` is removed. A despawned entity loses both. A collider whose body is removed stays where it is, without a body |
| `sync_new_bodies` | Creates a Rapier body for each entity that gained `RigidBodyType`, at the place of the entity in the world. A collider that the entity has already is attached to the body |
| `sync_new_colliders` | Creates a Rapier collider for each entity that gained `Collider`, and updates the collider of an entity whose `Collider` changed. See [Collider](#collider) |
| `apply_forces` | Applies `ExternalForce` and `ExternalImpulse` |
| `physics_step` | Advances the Rapier world by one step |
| `sync_transforms_to_ecs` | Writes position and rotation of dynamic and kinematic bodies into `Transform`. For an entity with a parent it writes the pose under that parent. Scale is kept |
| `sync_velocities_from_rapier` | Copies body velocity into `Velocity` |

## Components

**Place in the world.** A body or a collider is created where its entity is in the world: the `Transform` of the entity and those of its parents are multiplied. An entity without a `Transform` is where its parent is, or at the origin. The pose of a body is written back only to an entity that has a `Transform`.

**Any order.** `RigidBodyType` and `Collider` can be added and removed in any order, in the same frame or in different ones. After the systems ran, an entity with both has a collider attached to its body, an entity with only a `Collider` has a collider without a body, and an entity with neither has nothing in Rapier ([REQ-PHYS-011](../requirements/physics/REQ-PHYS-011.md)).

| Component | Effect today |
|---|---|
| `RigidBodyType` | Creates a body. `Dynamic` (default), `Static`, `KinematicPositionBased` or `KinematicVelocityBased` |
| `Collider` | Creates a collider. See below |
| `Velocity` | Read only. `linear` and `angular` are overwritten with the body's velocity after each step. Values set by the game are ignored |
| `ExternalImpulse` | `impulse` and `torque_impulse` are applied once, then reset to zero |
| `ExternalForce` | `force` and `torque` are applied, but they accumulate. See [Not working yet](#not-working-yet) |
| `GravityScale`, `Damping`, `CollisionGroups`, `Ccd`, `LockedAxes`, `Sensor` | None. No system reads them |

A kinematic body is created with the right Rapier type, but nothing moves it: its `Transform` and `Velocity` are not copied to Rapier after creation.

### Collider

| Field | Default | Meaning |
|---|---|---|
| `shape` | Sphere, radius `0.5` | A `ColliderShape` |
| `sensor` | `false` | A sensor does not push other bodies; they pass through it. Set with `.sensor()` |
| `friction` | `0.5` | Set with `.with_friction(f)` |
| `restitution` | `0.0` | Bounciness. Set with `.with_restitution(r)` |
| `density` | `1.0` | The body's mass is computed from this and the shape. Set with `.with_density(d)` |

| `ColliderShape` | Constructor on `Collider` |
|---|---|
| `Box { half_extents }` | `Collider::cuboid(half_x, half_y, half_z)` |
| `Sphere { radius }` | `Collider::sphere(radius)` |
| `Capsule { half_height, radius }`, along Y | `Collider::capsule(half_height, radius)` |
| `Cylinder { half_height, radius }`, along Y | `Collider::cylinder(half_height, radius)` |
| `Cone { half_height, radius }`, along Y | `Collider::new(shape)` |
| `ConvexHull { points }` | `Collider::new(shape)` |
| `TriMesh { vertices, indices }` | `Collider::new(shape)` |

**Scale.** The shape is multiplied by the scale of the entity in the world, as it is when the collider is created or the `Collider` component changes: a `Collider::cuboid(0.5, 0.5, 0.5)` on an entity with scale `(2, 1, 1)` has half-extents `(1, 0.5, 0.5)`. A sphere, capsule, cylinder or cone whose scale is not the same on every axis becomes a convex shape with flat faces. A later change of the scale alone is not followed ([REQ-PHYS-004](../requirements/physics/REQ-PHYS-004.md)).

**A shape that cannot be built.** A convex hull without three points that span it, or a triangle mesh with no triangle or with an index that names no vertex, gives no collider. A warning in the log names the entity and the shape, once for each change of the component. The body of the entity is created as usual ([REQ-PHYS-012](../requirements/physics/REQ-PHYS-012.md)).

**Changes.** When the `Collider` component changes, the collider in Rapier gets the new shape, friction, restitution, density and sensor switch. It stays the same collider, so a contact that exists goes on.

**Without a body.** A collider whose entity has no `RigidBodyType` is placed where the entity is when the collider is created. It does not follow the entity afterwards ([REQ-PHYS-004](../requirements/physics/REQ-PHYS-004.md)).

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

No event is sent for a collider whose entity is gone. `ContactForceEvent` exists and is never sent.

## Queries

`PhysicsWorld` is a resource. It is exported as `vibe_engine::advanced::PhysicsWorld`.

```rust,no_run
use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::prelude::*;

fn look_down(physics: Res<PhysicsWorld>) {
    let origin = Vec3::new(0.0, 10.0, 0.0);
    if let Some(hit) = physics.ray_cast(origin, Vec3::NEG_Y, 100.0, true) {
        println!("{:?} is {} below, at {:?}", hit.entity, hit.distance, hit.point);
    }
}
```

| Method | Returns |
|---|---|
| `ray_cast(origin, direction, max_distance, solid)` | The nearest `RayHit`, with `entity`, `distance` and `point`. With `solid` set, a ray that starts inside a shape hits it at distance 0 |
| `point_intersections(point)` | Every entity whose collider contains the point |
| `body_handle(entity)`, `collider_handle(entity)` | The Rapier handle of an entity |
| `body_entity(handle)`, `collider_entity(handle)` | The entity of a Rapier handle |
| `bodies()`, `bodies_mut()`, `colliders()`, `colliders_mut()` | The Rapier sets, for direct access |

Pass a `direction` of length 1, so that `distance` and `max_distance` are in world units.

`RayHit::normal` is always zero. Both queries test every collider in the world, one by one, and have no filter.

The Rapier types are re-exported as `vibe_engine::physics::advanced::rapier3d`. Changing a body through `bodies_mut()` is the only way to set a velocity or move a kinematic body today.

## Features

| Feature | Backend |
|---|---|
| `3d` (default) | `rapier3d` |
| `2d` | `rapier2d`. Used only when `3d` is off |

`vibe-engine` uses the default, so games built on it get 3D. The 2D code is not built or tested by CI ([REQ-PHYS-007](../requirements/physics/REQ-PHYS-007.md)).

## Not working yet

- **The drawn pose is not interpolated** between two steps of the simulation ([REQ-PHYS-003](../requirements/physics/REQ-PHYS-003.md), criterion 2).
- **`ContactForceEvent` is never sent.**
- **`Transform`, `Velocity` and `RigidBodyType` are read only at creation.** An initial `Velocity` is ignored. Changing one of them afterwards does not reach Rapier, and a changed `Transform` on a dynamic or kinematic body is overwritten after the next step. A collider without a body does not follow its entity ([REQ-PHYS-004](../requirements/physics/REQ-PHYS-004.md)).
- **The 2D backend is not built or tested** ([REQ-PHYS-007](../requirements/physics/REQ-PHYS-007.md)).
- **Physics in scene files is dropped.** The scene builder methods `rigid_body`, `with_physics`, `collider_box`, `collider_sphere`, `collider_capsule` and `collider_cylinder` write `RigidBody` and `Collider` entries into the scene document. The scene spawner does not know these names and skips them, so the spawned entities have no physics components ([REQ-SCENE-003](../requirements/scene/REQ-SCENE-003.md)).
- **`GravityScale`, `Damping`, `LockedAxes` and `Ccd` have no effect.** No system reads them ([REQ-PHYS-008](../requirements/physics/REQ-PHYS-008.md)).
- **`CollisionGroups` has no effect.** Every collider touches every other collider ([REQ-PHYS-009](../requirements/physics/REQ-PHYS-009.md)).
- **The `Sensor` component has no effect.** Use the `sensor` field of `Collider`, which works ([REQ-PHYS-010](../requirements/physics/REQ-PHYS-010.md)).
- **Ray casts return no surface normal**, cannot be filtered, and slow down in proportion to the number of colliders.
- **There are no joints, shape casts or character controller.**
