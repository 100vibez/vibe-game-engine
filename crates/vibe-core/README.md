# vibe-core

Use `App` to run systems on a world of entities and components. Import the
[entity component system](https://docs-next.vibe-engine.com/architecture/ecs)
from `vibe_core::ecs`. A plugin can add systems to specific phases of the frame.

## Run one frame without a window

`App::add_system` schedules `drive` in the update phase. With a fixed frame length
of 100 milliseconds, the car moves one unit. `CorePlugin` then computes the wheel's
world position from its local transform and its parent's transform.

```rust
use std::time::Duration;
use vibe_core::ecs::{component, Query, Res, With};
use vibe_core::{App, Clock, CorePlugin, GlobalTransform, Parent, Time, Transform};

struct Car;
component!(Car);

/// Moves every car by 10 units in each second.
fn drive(time: Res<Time>, mut cars: Query<&mut Transform, With<Car>>) {
    for mut transform in &mut cars {
        transform.position.x += 10.0 * time.delta_secs();
    }
}

let mut app = App::new();
app.add_plugin(CorePlugin)
    // Frames of a fixed length. Without this, the app reads the clock of the machine.
    .insert_resource(Clock::with_frames_of(Duration::from_millis(100)))
    .add_system(drive);

let world = app.world_mut();
let car = world.spawn((Car, Transform::default()));
let wheel = world.spawn((Transform::from_xyz(2.0, 0.0, 0.0), Parent::new(car)));

app.update();

// The wheel moved with the car.
let place = app.world().get::<GlobalTransform>(wheel).expect("added with `Transform`");
assert_eq!(place.position().x, 3.0);
```

Use `App::run` for the window loop or `App::run_without_window` for a loop
without a window. See [The App and the Frame Loop](https://docs-next.vibe-engine.com/architecture/app-and-frame-loop)
for system order, time steps and how to end the loop.

## License

MIT License - see LICENSE file in repository root.
