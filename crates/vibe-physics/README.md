# vibe-physics

Use `vibe-physics` to simulate 3D rigid bodies and colliders. `PhysicsPlugin`
runs the simulation in the fixed step. A `vibe-engine` game includes the plugin
by default. See [Physics](https://docs-next.vibe-engine.com/systems/physics)
for components, collision events and current limits.

## Drop a ball onto a box

This standalone app advances one fixed step per frame and prints the entities
that begin touching.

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

## Query the world

Use `PhysicsWorld::ray_cast` to find a hit and its surface normal.
`ray_cast_filtered` can exclude an entity or skip sensors. Use `shape_cast`
to sweep a shape and `point_intersections` to find colliders at a point.
See [Queries](https://docs-next.vibe-engine.com/systems/physics#queries)
for examples.

## Shared source

`vibe-physics-2d` builds the same source with `rapier2d`. When changing shared
code, test both crates. See [Physics in 2D](https://docs-next.vibe-engine.com/systems/physics#physics-in-2d)
for the differences and how to run both simulations in one app.

## License

MIT License - see LICENSE file in repository root.
