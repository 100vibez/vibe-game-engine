# The App and the Frame Loop

A program of the engine is an `App`: the world of the ECS, the systems of each phase of the frame, and the loop that runs them once for each frame. `Game` puts together an `App` with the default plugins, a scene and the renderer. This page describes both, and what happens in one frame.

The order of systems inside a phase, events and the fixed step are described in more detail in [Entity Component System](ecs.md).

## App

`App::new()` gives an app with an empty world and these parts of the engine, and nothing else:

- the resources `Time`, `Clock`, `FixedTime`, `WorldClock`, `CursorGrab`, `InputSource` and `EndRequest`;
- the event type `WindowReport`, which carries what the window reported;
- three systems in the phase `Input`: the one that writes `Time`, the one that drops the events that every reader has had, and the one that turns a new size of the window into the resource `PendingResize`.

An app made this way has no input state and draws nothing. Plugins add the rest.

| Method | What it does |
|---|---|
| `add_plugin(plugin)` | Calls the `build` method of the plugin with the app, at once |
| `add_system(system)` | Adds a system to the phase `Update` |
| `add_system_in(phase, system)` | Adds a system to the phase named |
| `add_startup_system(system)` | Adds a system that runs once, in the first update, before the systems of the first frame |
| `add_pre_startup_system(system)` | Adds a system that runs once, before the startup systems. `Game` loads its scene here |
| `add_event::<E>()` | Adds an event type. Adding a type twice is the same as adding it once |
| `insert_resource(value)` | Puts a resource into the world, in place of one of the same type |
| `world()`, `world_mut()` | The world |
| `update()` | Runs one frame, without a window |
| `run()` | Opens the window and runs frames until it is closed or a system asks to end ([Ending the app](#ending-the-app)) |
| `run_without_window()` | Runs frames without a window until a system asks to end |
| `end_asked()` | Whether a system asked to end |
| `systems()` | The phases, each with the names of its systems in the order in which they run |
| `check_order(true)`, `unordered_systems()` | Look for systems of one phase that change the same data with no order between them |

The methods that add something return `&mut App`, so they chain. `run` takes the `App` by value, so it is called in a statement of its own:

```rust,no_run
use vibe_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_plugin(DefaultPlugins)
        .insert_resource(WindowConfig::new("My Game", 1280, 720))
        .add_system(hello);
    vibe_engine::setup_renderer(&mut app);
    app.run();
}

fn hello(time: Res<Time>) {
    println!("frame {}", time.frame_count());
}
```

## Plugins

A plugin is a type that implements `Plugin`. Its method `build(&self, app: &mut App)` adds systems, resources and event types. The method `name` gives the name that the log shows when the plugin is added; by default it is the name of the type.

`add_plugin` calls `build` at once, so plugins are built in the order in which they are added.

| Plugin | Crate | What it adds |
|---|---|---|
| `CorePlugin` | `vibe-core` | The system `propagate_transforms`, in the phase `Derive` ([REQ-CORE-001](../requirements/core/REQ-CORE-001.md)) |
| `InputPlugin` | `vibe-input` | The resources `Keyboard`, `Mouse`, `Touches`, `Gamepads` and `InputActions`, and the systems that write the first four in the phase `Input`. The resources `InputPlayer` and `InputRecorder`, and their systems at the start of the phase `Input`, before the clock. See [Input](../systems/input.md) |
| `AssetPlugin` | `vibe-engine` | The table of asset names, `AssetNames`, and systems in the phase `Derive` that give an entity the handles of the assets that its `Mesh`, `Material`, `Sprite`, `SpriteAnimation`, `Skybox`, `TextOnScreen` and `TextInWorld` name. Also the system that gives each sprite with a `SpriteAnimation` the frame of its list |
| `PhysicsPlugin` | `vibe-physics` | `PhysicsConfig` unless the app has one, the physics world, the collision events, and the systems of physics in the phase `FixedStep`. See [Physics](../systems/physics.md) |
| `DefaultPlugins` | `vibe-engine` | `CorePlugin`, `InputPlugin`, `AssetPlugin`, `PhysicsPlugin`, `CameraViewPlugin`, `UiPlugin` and `AudioPlugin` |
| `FlyCameraPlugin` | `vibe-engine` | `FlyCameraSettings` unless the app has them, and a system in the phase `Update` that moves the camera with the keyboard and turns it with the mouse |

No plugin draws. `vibe_engine::setup_renderer(&mut app)` adds the system of the phase `Draw` that draws the world; `Game` calls it.

## Game

`Game` is a builder for a game whose content is a scene. Its methods are listed in [Scene-Driven Games](../scenes/scene-driven-games.md#builder-methods). `Game::into_app` puts the `App` together, in this order:

1. A `WindowConfig` with the title and size of the builder, resizable and with vertical sync, unless the game gave one with `Game::resource`.
2. `DefaultPlugins`.
3. The renderer settings, `RenderConfigResource`, from `render_pipeline_config` or the defaults.
4. The components that a scene of the game can have, `ComponentRegistry`.
5. With a scene: the system that loads it, as a system that runs before the startup systems ([REQ-SCENE-008](../requirements/scene/REQ-SCENE-008.md)).
6. The system that draws, with `setup_renderer`.

A plugin given with `Game::plugin` is built when that method is called, so before all of the above. A resource that it inserts, such as `PhysicsConfig` or `InputActions`, is kept by the default plugins.

`Game::run` is `into_app()` followed by `App::run`.

## The window loop

`App::run` inserts the default `WindowConfig` when the app has none, and starts the event loop of `winit`. The loop does not wait for events: after each frame it asks the window for the next one at once.

When the loop starts, it creates the window from `WindowConfig`: its title, its size in logical pixels, and whether it can be resized. Then it inserts the resource `WindowHandle`, which gives systems the window.

The loop then handles what the window reports ([REQ-CORE-013](../requirements/core/REQ-CORE-013.md)):

| The window reports | The loop |
|---|---|
| That it is to be closed | Ends the loop |
| That it is to be redrawn | Runs one frame with `App::update`, then asks for the next redraw. After a frame in which a system asked to end, it ends the loop instead |
| A key, a move of the pointer, that it entered or left the window, a motion of the mouse itself, a mouse button, the wheel, a touch, a new size, a change of focus | Sends it into the world as a `WindowReport` event. While a recording of input plays (`InputSource::Recording`), only a new size |
| Anything else | Nothing |

The loop changes nothing else in the world; it reads only `InputSource`. Time, input and the new size are written by systems of the frame, so a test that calls `App::update` and sends `WindowReport` events by hand gets the same state as a game with a window.

## Ending the app

A system asks the app to end with the resource `EndRequest` ([REQ-CORE-024](../requirements/core/REQ-CORE-024.md)):

```rust
use vibe_engine::core::EndRequest;
use vibe_engine::prelude::*;

fn quit_on_escape(keyboard: Res<Keyboard>, mut end: ResMut<EndRequest>) {
    if keyboard.just_pressed(KeyCode::Escape) {
        end.ask();
    }
}
```

The frame in which it asks runs to its end: every phase, the systems that run after the one that asked, and the picture. A system with work to do before the end, such as saving, reads `EndRequest::is_asked` in that frame. Then no frame follows:

| Where the game runs | What happens |
|---|---|
| In its window, `App::run` | The loop ends, the window closes, the world is dropped and `run` returns. A sound that plays stops when the world is dropped |
| Without a window, `App::run_without_window` | It returns. The app and its world are kept |
| In the editor's Viewport | The program of the game ends, and the editor leaves Play as Stop does, with the notice "The game ended" |

`App::update` does not read the request: a test that calls it runs as many frames as it calls, and reads `App::end_asked`. Nothing takes the request back. A plugin has no step of its own at the end; what it keeps in the world is dropped with the world.

## One frame

`App::update` runs one frame. On its first call it runs the systems that run once: first those added with `add_pre_startup_system`, then those added with `add_startup_system` ([REQ-CORE-003](../requirements/core/REQ-CORE-003.md)).

Then it runs the six phases in order ([REQ-CORE-010](../requirements/core/REQ-CORE-010.md)). Every system of a phase has finished, and what it asked for through commands is in the world, before the next phase starts. With `Game`, these systems of the engine are in the phases:

| Phase | Systems of the engine |
|---|---|
| `Input` | What the gamepads did is sorted into this step, after the loads of a recording are settled and before the player and the recorder ([REQ-INPUT-021](../requirements/input/REQ-INPUT-021.md)). The player and the recorder of input set the length of the frame while they play or record ([REQ-INPUT-013](../requirements/input/REQ-INPUT-013.md), [REQ-INPUT-015](../requirements/input/REQ-INPUT-015.md)). The clock writes `Time` from `Clock`. Events that every reader has had are dropped ([REQ-CORE-012](../requirements/core/REQ-CORE-012.md)). A new size of the window becomes `PendingResize`. `CursorGrab` follows the focus and its release key ([REQ-INPUT-011](../requirements/input/REQ-INPUT-011.md)). The systems of `InputPlugin` write `Keyboard`, `Mouse` and `Touches`; `Gamepads` is written by then. Then the systems of `UiPlugin` give the keys and the mouse to the menu in front, which takes what it uses, and suspend `CursorGrab` while a menu takes the input ([REQ-UI-004](../requirements/ui/REQ-UI-004.md)) |
| `FixedStep` | Physics. The phase runs zero or more times, once for each fixed step of time that has passed ([REQ-CORE-002](../requirements/core/REQ-CORE-002.md)) |
| `Update` | None, unless `FlyCameraPlugin` is added. A system of the game that names no phase is here |
| `Derive` | `propagate_transforms` writes `GlobalTransform` ([REQ-CORE-016](../requirements/core/REQ-CORE-016.md)). The systems of `AssetPlugin` write the frames of sprites that play ([REQ-RND-050](../requirements/rendering/REQ-RND-050.md)) and the asset handles |
| `Collect` | When `CursorGrab` changed, the window is told to hold and hide the cursor, or to free and show it |
| `Draw` | The system that `setup_renderer` adds |

The system of `Draw` does this:

- In the first frame in which there is a `WindowHandle`, it creates the renderer from `RenderConfigResource`, `TextureSettings` and the `vsync` of `WindowConfig`, and draws nothing. When that fails, it writes the error to the log and tries again in the next frame.
- In every later frame, it applies a `PendingResize` and removes it, reads cameras, lights and meshes from the world, draws them and presents the picture. What physics moves is drawn between its last two fixed steps ([The drawn pose](../systems/physics.md#the-drawn-pose)). See [Rendering Overview](../rendering/overview.md).
- When the window gives no picture to draw into, the frame is not drawn. When the surface reports the window as hidden from view, the frame also waits 10 ms, so that the loop does not use a whole processor core.

With vertical sync, presenting the picture waits for the display, and that sets the rate of the loop. Without it, presenting does not wait if the surface offers a way not to, and the loop runs as fast as it can ([REQ-RND-034](../requirements/rendering/REQ-RND-034.md)).

Everything runs on the main thread: the window loop, the systems of every phase and the drawing.

## Time

`Time` is the time of the frame:

| Method | Returns |
|---|---|
| `delta()`, `delta_secs()` | The length of this frame, as a `Duration` or as `f32` seconds |
| `elapsed()`, `elapsed_secs()` | The total of the lengths of all frames so far |
| `frame_count()` | The number of frames so far |

The length of a frame comes from the resource `Clock`. It reads the clock of the machine; the first frame has a length of zero. A frame that took longer than `Clock::max_frame`, 250 ms by default, counts as that long, so that a pause, such as moving the window, is not followed by a jump. A test gives every frame the same length with `Clock::with_frames_of` or `Clock::set_frame`, and the clock of the machine is then not read; `Clock::use_machine` reads it again. A recording of input that plays or records does the same with the fixed step ([Input](../systems/input.md#recording-and-playing-input)):

```rust
use std::time::Duration;
use vibe_engine::core::Clock;
use vibe_engine::prelude::*;

let mut app = App::new();
app.insert_resource(Clock::with_frames_of(Duration::from_millis(20)));
app.update();
app.update();

let time = app.world().resource::<Time>();
assert_eq!(time.frame_count(), 2);
assert_eq!(time.elapsed(), Duration::from_millis(40));
```

While the phase `FixedStep` runs, `Time::delta` is the length of one step, `FixedTime::step`, 1/60 of a second by default; after it, `delta` is the length of the frame again. See [The fixed step](ecs.md#the-fixed-step).

### The time of the world

`Time` goes on from the start of the program. The time in the world of a game is the resource `WorldClock` ([REQ-CORE-035](../requirements/core/REQ-CORE-035.md)). It moves by one fixed step at a time, and a game can stop it, set it and save it. Use it for what should be the same after a saved game is loaded, or after a part of the world was removed and loaded again: a gust, a ring that closes, the movement of plants.

| Method | What it does |
|---|---|
| `now()` | The time at the last step, for systems of the phase `FixedStep` |
| `drawn(&fixed_time)` | The time of the picture, between the last two steps, for systems that draw |
| `set(time)` | Goes to a time, earlier or later |
| `pause()`, `resume()`, `is_paused()` | Stops the clock and lets it go on. Physics and `Time` do not stop |

```rust
use std::time::Duration;
use vibe_engine::ecs::{Query, Res};
use vibe_engine::prelude::*;

/// A reed that swings once in four seconds. It needs no memory: its place follows from the time.
fn sway(clock: Res<WorldClock>, fixed: Res<FixedTime>, mut reeds: Query<&mut Transform>) {
    let turns = clock.drawn(&fixed).as_secs_f64() / 4.0;
    let angle = 0.2 * (turns.fract() * std::f64::consts::TAU).sin() as f32;
    for mut reed in &mut reeds {
        reed.rotation = Quat::from_rotation_z(angle);
    }
}

let mut app = App::new();
app.add_system(sway);

// Go on from a saved game.
app.world_mut().resource_mut::<WorldClock>().set(Duration::from_secs(90));
```

## Without a window

`App::update` runs a frame without a window, for tests and tools. `App::run_without_window` runs frames until a system asks to end. The drawing system of `setup_renderer` waits for a `WindowHandle`, so it draws nothing then. `Game::into_app` gives the app of a game without opening a window; its first update loads the scene and runs the startup systems.

## Known limitations

- `WindowConfig` is read once, when the window is created, and its `vsync` once, when the renderer is created. Changing the resource later has no effect.
- There is no full screen mode in `WindowConfig`.
- A game cannot add a phase.
