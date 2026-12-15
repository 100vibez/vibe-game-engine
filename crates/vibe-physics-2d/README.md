# vibe-physics-2d

Rigid bodies and colliders in 2D for the Vibe game engine, simulated by [Rapier](https://rapier.rs/).

It is the source of [`vibe-physics`](../vibe-physics/README.md), built for two dimensions with
`rapier2d` ([ADR-0079](../../docs/decisions/ADR-0079-physics-in-2d-beside-3d.md)). The types have
the names of the 3D crate, with 2D values: `Collider::circle`, `Velocity { linear: Vec2,
angular: f32 }`, `LockedAxes { translation_x, translation_y, rotation }`, a `Vec2` of gravity in
`PhysicsConfig`, a `Vec2` in `CharacterMotion::walk`. There are no shapes from models.

It also has what 3D has not: colliders solid from one side only, `OneWay` and `PassOneWay`, for
platforms that a body or a character jumps through from below and stands on from above
([ADR-0113](../../docs/decisions/ADR-0113-a-character-and-one-way-colliders-in-2d.md)).

The simulation is in the plane of x and y. A body writes x, y and its angle about z into the
`Transform` of its entity, and keeps z and the scale, so a sprite stays at the depth the game gave it.

## Example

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

The test `req_phys_007_a_body_falls_onto_a_box` does the same. The crate does not run doctests:
the samples in the shared source are for 3D.

## With 3D physics

A game that has both adds both plugins, `vibe_physics::PhysicsPlugin` and
`vibe_physics_2d::PhysicsPlugin`. A body is simulated by the crate whose `RigidBodyType` and
`Collider` it has, and bodies of the two crates do not touch. In each fixed step the systems of
2D run after those of 3D (the groups `vibe_core::PhysicsSystems::Dim3` and `Dim2`).
`vibe-engine` does not re-export this crate: a game that wants it depends on it.

## License

MIT License - see LICENSE file in repository root.
