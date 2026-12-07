# Physics

`vibe-physics` wraps the [Rapier](https://rapier.rs/) physics engine. A game adds components to entities, a set of systems copies them into a Rapier world, steps it, and writes the resulting positions back to `Transform`.

This page describes what the crate does today. The integration is incomplete: the plugin does not run the simulation, and several components have no effect. Read [Not working yet](#not-working-yet) before relying on it.

## Running the simulation

`PhysicsPlugin` is part of `DefaultPlugins`, so `Game` and any app that adds `DefaultPlugins` already have it. The plugin inserts the `PhysicsConfig` and `PhysicsWorld` resources and nothing else. It registers no systems, so bodies do not move until the game adds the systems itself ([REQ-PHYS-001](../requirements/physics/REQ-PHYS-001.md)).

```rust,no_run
use vibe_engine::physics::{
    apply_forces, physics_step, sync_new_bodies, sync_new_colliders, sync_removed_bodies,
    sync_transforms_to_ecs, sync_velocities_from_rapier,
};
use vibe_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_plugin(DefaultPlugins);

    // The plugin does not register these.
    app.add_system(
        (
            sync_removed_bodies,
            sync_new_bodies,
            sync_new_colliders,
            apply_forces,
            physics_step,
            sync_transforms_to_ecs,
            sync_velocities_from_rapier,
        )
            .chain(),
    );

    let world = app.world_mut();

    // Ground: a static box, 20 x 1 x 20.
    world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        GlobalTransform::default(),
        RigidBodyType::Static,
        Collider::cuboid(10.0, 0.5, 10.0),
    ));

    // A ball that falls onto it.
    world.spawn((
        Transform::from_xyz(0.0, 5.0, 0.0),
        GlobalTransform::default(),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5).with_restitution(0.6),
        Velocity::default(),
    ));

    app.run();
}
```

The order matters. `sync_new_bodies` must run before `sync_new_colliders`, or a collider is created without its body and stays at the origin. `.chain()` fixes the order.

This sample simulates the bodies but does not draw them. The `physics-demo` example adds the same systems and draws the bodies with its own system in the phase `Draw`.

| System | What it does |
|---|---|
| `sync_removed_bodies` | Removes the Rapier body or collider when `RigidBodyType` or `Collider` is removed or the entity is despawned |
| `sync_new_bodies` | Creates a Rapier body for each entity that gained `RigidBodyType`, at the position and rotation of its `Transform` |
| `sync_new_colliders` | Creates a Rapier collider for each entity that gained `Collider`, attached to the entity's body if it already exists |
| `apply_forces` | Applies `ExternalForce` and `ExternalImpulse` |
| `physics_step` | Advances the Rapier world by one step |
| `sync_transforms_to_ecs` | Copies position and rotation of dynamic and kinematic bodies into `Transform` |
| `sync_velocities_from_rapier` | Copies body velocity into `Velocity` |

## Components

`Transform` is required: `sync_new_bodies` skips an entity without one.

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

Sizes are in world units and are not multiplied by the entity's scale. If a convex hull or triangle mesh cannot be built, a sphere of radius `0.5` is used instead, without a warning.

A collider is read once, when it is created. Later changes to the component are ignored.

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

The entity needs an `ExternalImpulse` component, for example `ExternalImpulse::default()`, and `apply_forces` has to be registered.

## Configuration

`PhysicsConfig` is a resource. Systems can change it, and the next step uses the new values.

| Field | Default | Meaning |
|---|---|---|
| `gravity` | `(0, -9.81, 0)` | Gravity vector |
| `timestep` | `PhysicsTimestep::Fixed(1.0 / 60.0)` | Length of one step in seconds. `Variable` is accepted but behaves as `Fixed(1.0 / 60.0)` |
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

To start with other values, insert the resource after the plugins: `app.insert_resource(PhysicsConfig::new().with_gravity(Vec3::new(0.0, -20.0, 0.0)))`. `PhysicsPluginWithConfig::new(config)` does the same as `PhysicsPlugin` with a given configuration, but `DefaultPlugins` adds `PhysicsPlugin`, and whichever plugin is added last replaces both resources.

`physics_step` runs once per rendered frame and always advances by `timestep`. The simulation therefore runs faster on a display with a higher refresh rate ([REQ-PHYS-003](../requirements/physics/REQ-PHYS-003.md)).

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

- **The plugin runs nothing.** The systems have to be added by hand, as shown above ([REQ-PHYS-001](../requirements/physics/REQ-PHYS-001.md)).
- **Collision events are never sent.** `CollisionStarted`, `CollisionStopped` and `ContactForceEvent` exist and the plugin registers them, but `physics_step` does not collect events from Rapier ([REQ-PHYS-001](../requirements/physics/REQ-PHYS-001.md)).
- **`ExternalForce` grows every frame.** The force is added again on each frame without being reset, so a constant value gives an increasing acceleration, and the body never sleeps ([REQ-PHYS-002](../requirements/physics/REQ-PHYS-002.md)).
- **Speed depends on the frame rate.** There is one fixed step per rendered frame ([REQ-PHYS-003](../requirements/physics/REQ-PHYS-003.md)).
- **Components are read only at creation.** An initial `Velocity` is ignored. Changing `Transform`, `Velocity`, `RigidBodyType` or `Collider` afterwards does not reach Rapier, and a changed `Transform` on a dynamic or kinematic body is overwritten after the next step ([REQ-PHYS-004](../requirements/physics/REQ-PHYS-004.md)).
- **A collider without a body is placed at the origin**, whatever the entity's `Transform` is. Scale is ignored for every collider ([REQ-PHYS-005](../requirements/physics/REQ-PHYS-005.md)).
- **Bodies with a parent are misplaced.** The world position from Rapier is written into the local `Transform` ([REQ-PHYS-006](../requirements/physics/REQ-PHYS-006.md)).
- **The 2D backend is not built or tested** ([REQ-PHYS-007](../requirements/physics/REQ-PHYS-007.md)).
- **Physics in scene files is dropped.** The scene builder methods `rigid_body`, `with_physics`, `collider_box`, `collider_sphere`, `collider_capsule` and `collider_cylinder` write `RigidBody` and `Collider` entries into the scene document. The scene spawner does not know these names and skips them, so the spawned entities have no physics components ([REQ-SCENE-003](../requirements/scene/REQ-SCENE-003.md)).
- **`GravityScale`, `Damping`, `LockedAxes` and `Ccd` have no effect.** No system reads them ([REQ-PHYS-008](../requirements/physics/REQ-PHYS-008.md)).
- **`CollisionGroups` has no effect.** Every collider touches every other collider ([REQ-PHYS-009](../requirements/physics/REQ-PHYS-009.md)).
- **The `Sensor` component has no effect.** Use the `sensor` field of `Collider`, which works ([REQ-PHYS-010](../requirements/physics/REQ-PHYS-010.md)).
- **A body added after its collider does not get the collider, and removing only `RigidBodyType` loses the collider.** Rapier removes the attached collider with the body, the entity stays registered as having one, and no new collider is created ([REQ-PHYS-011](../requirements/physics/REQ-PHYS-011.md)).
- **A convex hull or triangle mesh that cannot be built becomes a sphere of radius `0.5`**, without a warning ([REQ-PHYS-012](../requirements/physics/REQ-PHYS-012.md)).
- **The configuration depends on the order of the plugins.** `PhysicsPlugin` and `PhysicsPluginWithConfig` each replace `PhysicsConfig` and `PhysicsWorld`, so the one added last wins ([REQ-PHYS-013](../requirements/physics/REQ-PHYS-013.md)).
- **The event queues are never cleared.** Nothing updates the `Events` resources that the plugin creates. They are empty today only because no event is sent ([REQ-PHYS-014](../requirements/physics/REQ-PHYS-014.md)).
- **`PhysicsTimestep::Variable` behaves as `Fixed(1.0 / 60.0)`** ([REQ-PHYS-015](../requirements/physics/REQ-PHYS-015.md)).
- **Ray casts return no surface normal**, cannot be filtered, and slow down in proportion to the number of colliders.
- **There are no joints, shape casts or character controller.**
