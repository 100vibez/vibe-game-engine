# Architecture Overview

Vibe is a Cargo workspace of Rust crates. A game depends on `vibe-engine`, which re-exports the others. The engine stores game state in an ECS world, opens a window with `winit`, and draws with `wgpu`.

This page describes what the code does today.

## Crates

| Crate | Contents | Vibe crates it depends on |
|---|---|---|
| `vibe-ecs` | The ECS: entities, components, resources, queries, systems and their order, events, `Parent` and `Children`. The only crate that names the ECS library | None |
| `vibe-core` | `App`, `Plugin`, the phases of the frame, `Time`, the window and the frame loop, `Transform`; the ECS names of a game, as `vibe_core::ecs` | `vibe-ecs` |
| `vibe-input` | `Keyboard`, `Mouse`, `Touches`, `InputActions`, and `InputPlugin`, which writes them | `vibe-core` |
| `vibe-renderer` | Camera, mesh, material and light components, shaders and render passes, drawing of text | `vibe-core`, `vibe-text` |
| `vibe-physics` | Rigid body and collider components on top of Rapier, in 3D | `vibe-core` |
| `vibe-physics-2d` | The same in 2D, built from the source of `vibe-physics` ([ADR-0076](../decisions/ADR-0076-physics-in-2d-beside-3d.md)). A game adds it beside the engine | `vibe-core` |
| `vibe-assets` | Loaders for glTF models, textures and HDR images, asset identifiers and pack files | `vibe-core` |
| `vibe-audio` | `AudioSource` and `AudioListener` components, `AudioVolumes`, and `AudioPlugin`, which plays them through rodio | `vibe-core`, `vibe-assets` |
| `vibe-text` | `Fonts`, `Text` and the layout of text, without the GPU | None |
| `vibe-scene` | `SceneDocument`, the entity builder and `SceneSpawner` | `vibe-core`, `vibe-renderer` |
| `vibe-engine` | `Game`, `DefaultPlugins`, the code that draws the ECS world, `SceneRenderer`, `HeadlessRenderer` and the prelude | All of the above, except `vibe-ecs` |
| `vibe-editor` | The editor application | `vibe-assets`, `vibe-core`, `vibe-engine`, `vibe-renderer`, `vibe-scene`, `vibe-text` |

`vibe-core` is not independent of the platform: it depends on `winit`. Its frame loop writes window events into the world as `WindowReport` events, and the systems of `InputPlugin` turn them into the input resources in the phase `Input`.

The editor draws its viewport with `SceneRenderer` of `vibe-engine`, as a game draws the same scene. It runs no `Game`. What it writes into a scene is in the shape that a game reads; scenes saved by older versions of the editor are not. See [Scene Format](../scenes/scene-format.md#scenes-from-the-editor).

`vibe-engine` exposes the other crates as modules: `vibe_engine::core`, `input`, `renderer`, `physics`, `assets`, `audio` and `scene`. `vibe_engine::prelude` holds the types most games need.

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
| `DefaultPlugins` | `CorePlugin`, `InputPlugin`, `AssetPlugin` and `PhysicsPlugin` |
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

Everything runs on the main thread: window events, systems and drawing. Each phase runs its systems one after another, because the multi-threaded executor of the ECS library is not enabled. Assets are loaded on the same thread, when they are first drawn.

## Platforms

The automated build and tests run on Linux. The code has no web or mobile target.
