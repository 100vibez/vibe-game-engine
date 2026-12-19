# vibe-physics-2d

Use `vibe-physics-2d` for rigid bodies and colliders in the XY plane. The
simulation updates a body's position in that plane and its rotation around Z.
It preserves the sprite's depth and scale. See
[Physics in 2D](https://docs-next.vibe-engine.com/systems/physics#physics-in-2d)
for character movement, one-way platforms and how to combine 2D and 3D physics.

## Drop a disc onto a box

```rust,ignore
use std::time::Duration;
use vibe_core::{App, Clock, Transform};
use vibe_physics_2d::prelude::*;

let mut app = App::new();
app.add_plugin(PhysicsPlugin)
    .insert_resource(Clock::with_frames_of(Duration::from_secs(1) / 60));

let world = app.world_mut();
// A box of 4 x 1 whose top is at y = 0.
world.spawn((
    Transform::from_xyz(0.0, -0.5, 0.0),
    RigidBodyType::Static,
    Collider::cuboid(2.0, 0.5),
));
// A disc in front of it, at the depth 1.
let disc = world.spawn((
    Transform::from_xyz(0.5, 2.0, 1.0),
    RigidBodyType::Dynamic,
    Collider::circle(0.25),
));

for _ in 0..120 {
    app.update();
}

// The disc fell and lies on the box, at the depth it had.
let place = app.world().get::<Transform>(disc).expect("the disc is there");
assert!((place.position.y - 0.25).abs() < 0.01);
assert_eq!(place.position.z, 1.0);
```

The test `req_phys_007_a_body_falls_onto_a_box` checks this behaviour. This
crate shares its source with `vibe-physics`, which runs the 3D doctests.

## Use 2D physics in a game

Depend directly on `vibe-physics-2d` and add `vibe_physics_2d::PhysicsPlugin`
to run the simulation. To read [2D components from scenes](https://docs-next.vibe-engine.com/scenes/scene-format#physics-in-2d),
also enable the `physics-2d` feature of `vibe-engine` and call
`.register_physics_2d()` on the `Game` builder. For
[colliders from tile maps](https://docs-next.vibe-engine.com/systems/physics#colliders-from-tile-maps),
add `TileCollidersPlugin`.

## License

MIT License - see LICENSE file in repository root.
