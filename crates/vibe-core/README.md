# vibe-core

The base of the Vibe game engine: the app and its frame, the entity component system, transforms and the window.

## What it offers

| Type or module | What it is |
|------|------------|
| `App` | The world, the systems of each phase of the frame, and the loop that runs them |
| `Plugin` | Adds systems, resources and event types to an app. `CorePlugin` adds the system that computes world transforms |
| `Phase` | The six phases of a frame: `Input`, `FixedStep`, `Update`, `Derive`, `Collect` and `Draw` |
| `ecs` | `World`, `Entity`, `Query`, `Commands`, `Res`, `ResMut`, events, the order of systems, and the macros `component!`, `resource!`, `event!` and `system_group!` |
| `Transform`, `GlobalTransform` | Components: the place of an entity under its parent, and in the world |
| `Parent`, `Children` | Components: the hierarchy. A game writes `Parent`, and the engine keeps `Children` |
| `Name`, `EntityId`, `ParentId`, `ChildrenIds` | Components: the name of an entity, and the ids that a scene file keeps |
| `Time`, `Clock`, `FixedTime` | Resources: the time of the frame, where its length comes from, and the fixed step |
| `StepPoses`, `Pose` | Resource: where the last fixed step moved the bodies from and to, for drawing between two steps |
| `WindowConfig`, `WindowHandle` | Resources: the settings of the window, and the window once it is open |
| `WindowReport` | Event: a key, the pointer, the mouse, a touch, a new size or a change of focus, as the window reported it |
| `EndRequest` | Resource: a system asks the app to end. The frame runs to its end, then the loop ends |

`ecs` is the list of the ECS names of the engine. They come from the crate `vibe-ecs`, the only code that names the library under it, and only `vibe-core` depends on that crate. Every other crate, and a game, takes its ECS names from here.

## Example

`App::update` runs one frame without a window, as a test does. `App::run` opens the window and runs frames until it is closed or a system asks to end with `EndRequest`; `App::run_without_window` runs frames until a system asks to end.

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

## Not there yet

- `WindowConfig` has no full screen mode, and a change after the window is open has no effect.
- A game cannot add a phase.

## Documentation

- [The App and the Frame Loop](../../docs/architecture/app-and-frame-loop.md)
- [Entity Component System](../../docs/architecture/ecs.md)

## License

MIT License - see LICENSE file in repository root.
