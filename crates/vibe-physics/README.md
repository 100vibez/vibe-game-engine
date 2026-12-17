# vibe-physics

Rigid bodies and colliders in 3D for the Vibe game engine, simulated by [Rapier](https://rapier.rs/).
The same source is built for 2D as [`vibe-physics-2d`](../vibe-physics-2d/README.md).

## What it offers

| Type | What it is |
|------|------------|
| `PhysicsPlugin`, `PhysicsPluginWithConfig` | Add the resources, the events and the systems of physics, which run in the phase `FixedStep` |
| `RigidBodyType` | Component: makes the entity a body. `Dynamic`, `Static`, `KinematicPositionBased` or `KinematicVelocityBased` |
| `Collider` | Component: the shape that touches others, with friction, restitution and density, or as a sensor; it can ask for `ContactImpact` |
| `Velocity` | Component: the velocity of the body, which a game can read and set |
| `ExternalForce`, `ExternalImpulse` | Components: a force in every step, and a push that is applied once |
| `GravityScale`, `Damping`, `LockedAxes`, `Ccd` | Components: how a body moves |
| `CollisionGroups` | Component: which colliders this collider touches |
| `CharacterController`, `CharacterMotion`, `CharacterState` | Components: a kinematic character that walks, climbs, falls, jumps and pushes; what the game asks of it; what it did |
| `CollisionStarted`, `CollisionStopped` | Events: two colliders began or stopped touching |
| `ContactImpact` | Event: two colliders met with force, with the point, the normal, the impulse and the speed |
| `PhysicsConfig` | Resource: gravity, solver iterations, pause |
| `PhysicsWorld` | Resource for [ray casts, shape casts and point queries](../../docs/systems/physics.md#queries). A ray hit includes the surface normal. Use `ray_cast_filtered` to exclude entities or sensors |

A `Game` and the default plugins of the engine add `PhysicsPlugin`. The simulation writes `Transform` and `Velocity` after each step, and a change that the game makes to them reaches it before the next step.

## Example

```rust
use std::time::Duration;
use vibe_core::ecs::EventReader;
use vibe_core::{App, Clock, Transform};
use vibe_physics::prelude::*;

fn on_contact(mut started: EventReader<CollisionStarted>) {
    for event in started.read() {
        println!("{:?} touches {:?}", event.entity_a, event.entity_b);
    }
}

let mut app = App::new();
app.add_plugin(PhysicsPlugin)
    // Frames of one fixed step each. Without this, the app reads the clock of the machine.
    .insert_resource(Clock::with_frames_of(Duration::from_secs(1) / 60))
    .add_system(on_contact);

let world = app.world_mut();
// The ground: a box of 20 x 1 x 20 whose top is at 0.
world.spawn((
    Transform::from_xyz(0.0, -0.5, 0.0),
    RigidBodyType::Static,
    Collider::cuboid(10.0, 0.5, 10.0),
));
let ball = world.spawn((
    Transform::from_xyz(0.0, 1.0, 0.0),
    RigidBodyType::Dynamic,
    Collider::sphere(0.5),
));

for _ in 0..60 {
    app.update();
}

// The ball fell and lies on the ground.
let place = app.world().get::<Transform>(ball).expect("the ball is there");
assert!((place.position.y - 0.5).abs() < 0.01);
```

## Source shared with 2D

The source in `src/` is built twice: as this crate, for 3D with `rapier3d`, and as `vibe-physics-2d`, for 2D with `rapier2d` ([ADR-0079](../../docs/decisions/ADR-0079-physics-in-2d-beside-3d.md)). The build script of each crate sets `cfg(dim3)` or `cfg(dim2)`; the crates have no features. A change here is built and tested for both. The tests of 2D are in `crates/vibe-physics-2d/src/tests/`.

## Not there yet

- A body or a collider does not follow a change of the parent of its entity.
- There are no joints.

## Documentation

[Physics](../../docs/systems/physics.md) in the book describes every component, the shapes, the queries and the known limits.

## License

MIT License - see LICENSE file in repository root.
