# Architecture Overview

Vibe is a Cargo workspace of Rust crates. A game depends on `vibe-engine`, which re-exports the others. The engine stores game state in an ECS world, opens a window with `winit`, and draws with `wgpu`.

This page describes what the code does today.

## Crates

The game starts with `vibe-engine`. Its `Game` builder connects the application loop, scene loading and rendering. The gameplay data lives in the ECS. Use the ECS interface exposed by the engine so the underlying library stays private to `vibe-ecs`. Look up [current dependency edges](../getting-started/specs.md#crates) in Cargo.

`vibe-core` is not independent of the platform: it depends on `winit`. Its frame loop writes window events into the world as `WindowReport` events, and the systems of `InputPlugin` turn them into the input resources in the phase `Input`.

The editor draws the scene with `SceneRenderer`. During [Play](../editor/projects-and-scenes.md#play-pause-and-stop) the game runs in a separate process and can send its frames back to the editor. See [API Documentation](../reference/api.md) for engine modules and exports.

## Two ways to start

`Game` is the short way. It opens a window, adds the default plugins, loads a scene and draws it. See [Scene-Driven Games](../scenes/scene-driven-games.md).

`App` is the layer below. It owns the world and the systems and runs the frame loop, but it draws nothing by itself:

```rust,no_run
use vibe_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_plugin(CorePlugin)
        .insert_resource(WindowConfig::new("My Game", 1280, 720))
        .add_system(hello);
    app.run();
}

fn hello(time: Res<Time>) {
    println!("frame {}", time.frame_count());
}
```

`add_plugin`, `insert_resource`, `add_system` and `add_system_in` return `&mut App`, and `run` takes the `App` by value. Keep the `App` in a variable and call `run` in a separate statement, as above.

To draw, an `App` needs a system in the phase `Draw`. `vibe_engine::setup_renderer(&mut app)` adds the one that `Game` uses.

## Plugins

A plugin is a type with a `build(&self, app: &mut App)` method that adds systems and resources.

| Plugin | What it adds |
|---|---|
| `CorePlugin` | The `propagate_transforms` system, in the phase `Derive` |
| `PhysicsPlugin` | The physics resources, and the systems of physics in the phase `FixedStep` |
| `InputPlugin` | The input resources, and the systems that write them in the phase `Input` |
| `DefaultPlugins` | Connects the core, input, assets, physics, camera view, game UI and audio. See [the plugin setup](https://github.com/100vibez/vibe-game-engine/blob/develop/crates/vibe-engine/src/convenience.rs) |
| `FlyCameraPlugin` | Moves the camera that is drawn from with the keyboard, and turns it with the mouse |

## The frame

`App::run` opens the window and starts the `winit` event loop. Window events arrive between frames. The loop adds each one to the world as an event, `WindowReport`, and writes nothing else ([REQ-CORE-013](../requirements/core/REQ-CORE-013.md)). Closing the window ends the loop.

Each time the window asks to be redrawn, the engine does this:

1. Calls `App::update`, which runs the six phases of the frame in order: `Input`, `FixedStep`, `Update`, `Derive`, `Collect`, `Draw` ([REQ-CORE-010](../requirements/core/REQ-CORE-010.md)). The picture is drawn by a system of `Draw`.
2. Asks for the next redraw.

The systems of `Input` start the frame. The first writes `Time` from the resource `Clock`. The systems of `vibe-input` clear the per-frame input state, such as `just_pressed`, and write `Keyboard`, `Mouse` and `Touches` from the reports. A new size becomes the resource `PendingResize`.

With `Game`, the system of `Draw` creates the renderer on the first frame, applies a pending resize, reads cameras, lights and meshes from the world, and draws them. The surface waits for the display's vertical blank unless `WindowConfig::vsync` is false; then it presents without waiting if it offers a way to ([REQ-RND-034](../requirements/rendering/REQ-RND-034.md)). See [Rendering Overview](../rendering/overview.md).

What is missing:

- Inside a phase, systems have no defined order unless one of them states it. See [Entity Component System](ecs.md).

## Threads

Window events and frame scheduling run on the main thread. The engine [loads and decodes assets](https://github.com/100vibez/vibe-game-engine/blob/develop/crates/vibe-engine/src/asset_loading.rs) on worker threads and collects completed assets into their stores.

## Platforms

See [Platforms](../getting-started/specs.md#platforms) for the current test matrix.
