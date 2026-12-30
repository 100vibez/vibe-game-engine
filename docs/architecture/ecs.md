# Entity Component System

Entities, components, resources, queries and systems of a game are in `vibe_engine::ecs`. The names come from the crate `vibe-ecs`, the only code of the engine that names the library under it; no other crate and no game depends on that crate or on the library ([ADR-0012](../decisions/ADR-0012-ecs-border.md), [REQ-CORE-006](../requirements/core/REQ-CORE-006.md), [REQ-CORE-017](../requirements/core/REQ-CORE-017.md)). `Entity`, `World`, `Query`, `Commands`, `RemovedComponents`, `Res`, `ResMut`, `EventReader`, `EventWriter` and the order of systems are types of the engine, each with a closed list of what it can do ([REQ-CORE-007](../requirements/core/REQ-CORE-007.md), [REQ-CORE-008](../requirements/core/REQ-CORE-008.md), [REQ-CORE-009](../requirements/core/REQ-CORE-009.md), [REQ-CORE-014](../requirements/core/REQ-CORE-014.md), [REQ-CORE-015](../requirements/core/REQ-CORE-015.md)); their documentation is in the API reference of `vibe_core::ecs`. `Component` and `Resource` are traits of the engine; a type gets them with `component!` and `resource!`, and one type is a component or a resource, not both. Ten names are still types of the library, so its documentation applies to them: `Event`; the filters `With`, `Without`, `Added`, `Changed`; `Ref` and `Mut`; `Tick`, `DetectChanges` and `DetectChangesMut`.

A system reads a resource with `Res<T>` and changes it with `ResMut<T>`; both say whether the value changed since the system last ran. A system that takes a resource that is missing stops the app. For a resource that may be missing it takes `OptionalRes<T>` or `OptionalResMut<T>`, and asks with `get`.

`vibe_engine::prelude` has the names that most games need: `Commands`, `Component`, `Entity`, `OptionalRes`, `Query`, `Res`, `ResMut`, `Resource`, `SystemOrder`, `With`, `Without` and `World`, and the macros `component!`, `resource!`, `event!` and `system_group!`. The others, such as `Added`, `Changed` or `RemovedComponents`, are in `vibe_engine::ecs`. The list is closed: a name of the library that is not there is not part of the engine.

This page also covers what Vibe adds: the `App` that holds the world, the built-in components and resources, and the entity hierarchy.

## Systems

A system is a function whose parameters say what it reads and writes. Add it with `App::add_system`, usually from a plugin:

```rust,no_run
use vibe_engine::prelude::*;

/// Turns every mesh around the Y axis. Hold Space to stop.
fn spin(
    time: Res<Time>,
    keyboard: Res<Keyboard>,
    mut query: Query<&mut Transform, With<Mesh>>,
) {
    if keyboard.pressed(KeyCode::Space) {
        return;
    }
    for mut transform in &mut query {
        transform.rotation *= Quat::from_rotation_y(time.delta_secs());
    }
}

struct SpinPlugin;

impl Plugin for SpinPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(spin);
    }
}

fn main() {
    let mut scene = SceneDocument::new("Spin");
    scene.spawn_cube().build();

    Game::new().scene_document(scene).plugin(SpinPlugin).run();
}
```

A game declares its own components and resources with the macros of the engine. It does not list the library in its own `Cargo.toml`, and the derives of the library are not used:

```rust
use vibe_engine::prelude::*;

struct Health(u32);
component!(Health);

#[derive(Default)]
struct Score(u32);
resource!(Score);
```

A type with parameters names them first: `resource!(<T> Cache<T>);`.

### Order

A frame is six phases, which run in this order ([REQ-CORE-010](../requirements/core/REQ-CORE-010.md)):

| Phase | What runs in it |
|---|---|
| `Phase::Input` | The clock, the dropping of old events, and the input state from what the window reported ([REQ-CORE-013](../requirements/core/REQ-CORE-013.md)) |
| `Phase::FixedStep` | Work at a fixed rate. It runs zero or more times in a frame; see below |
| `Phase::Update` | The logic of the game |
| `Phase::Derive` | Values computed from others. `propagate_transforms` is here |
| `Phase::Collect` | The copy of what the renderer needs. The window is told whether it holds the cursor ([REQ-INPUT-011](../requirements/input/REQ-INPUT-011.md)) |
| `Phase::Draw` | The picture. The renderer of a `Game` draws here |

`add_system` adds a system to `Update`. `add_system_in(Phase::Derive, system)` names the phase. Every system of a phase has finished, and what it asked for through commands is in the world, before the next phase starts. A game cannot add a phase.

A system added with `add_startup_system` runs once, in the first update, before the first frame ([REQ-CORE-003](../requirements/core/REQ-CORE-003.md)); the entities it spawns are there when the systems of the first frame run. The engine loads the initial scene of a `Game` before the startup systems.

Inside a phase, the order between two systems is not defined unless one of them states it ([REQ-CORE-011](../requirements/core/REQ-CORE-011.md)). A system, or several written together as a tuple, states it with `before`, `after`, `chain` and `in_group`, the methods of `SystemOrder` ([REQ-CORE-015](../requirements/core/REQ-CORE-015.md)). They give `OrderedSystems`, which an app takes where it takes a system. The order in which they were added does not count. Systems run one after another on the main thread.

```rust
use vibe_engine::prelude::*;

fn read_input() {}
fn move_player() {}
fn follow_camera() {}
fn play_steps() {}

let mut app = App::new();
// A row: each runs after the one before it.
app.add_system((read_input, move_player, follow_camera).chain());
// One system after another, wherever the other was added.
app.add_system(play_steps.after(move_player));
app.update();
```

A part of the engine, or a game, can name a group of its systems, so that other code states an order to the group and not to the functions inside it:

```rust
use vibe_engine::prelude::*;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Movement;
system_group!(Movement);

fn walk() {}
fn fall() {}
fn check_hits() {}

let mut app = App::new();
app.add_system((walk, fall).in_group(Movement));
app.add_system(check_hits.after(Movement));
app.update();
```

Orders that form a loop stop the app at the first update, with an error that names the systems. A system that is a function of the whole world states an order through `vibe_engine::ecs::world_system(function)`.

`App::systems` lists the phases with the names of their systems in the order in which they run. `App::check_order(true)`, called before the first frame, makes the app look for systems of one phase that change the same data with no order between them; `App::unordered_systems` gives what it found. A test of the engine keeps that list empty for the systems of the engine.

### The fixed step

The phase `FixedStep` does not follow the rate of the display ([REQ-CORE-002](../requirements/core/REQ-CORE-002.md)). The resource `FixedTime` holds the length of a step, 1/60 of a second unless the game sets another. In each frame the phase runs once for every whole step of time that has passed: no time at 144 frames per second in most frames, twice in a frame at 30. A system of this phase reads the step from `Time::delta`.

After a frame that is longer than `FixedTime::max_steps` steps, 8 by default, the rest of its time is dropped, so that one long pause is not followed by a burst of work. `FixedTime::interpolation` says how far the frame is between the last step and the next one, from 0 to 1, for a system that draws a thing between its last two fixed states. `WorldClock` counts the steps as the time of the world ([The time of the world](app-and-frame-loop.md#the-time-of-the-world)). The renderer does this for the bodies of physics, with the poses that the resource `StepPoses` holds ([The drawn pose](../systems/physics.md#the-drawn-pose)).

### The clock and the window

The first system of a frame writes `Time` from the resource `Clock` ([REQ-CORE-013](../requirements/core/REQ-CORE-013.md)). The clock reads the machine's, and the first frame has no length. A test sets the length of the frames with `Clock::set_frame` or `Clock::with_frames_of`; the clock of the machine is then not read, and two runs are the same. A frame that took longer than `Clock::max_frame`, 250 ms by default, counts as that long.

The window loop writes nothing to the world except the event `WindowReport`: a key, the pointer, a motion of the mouse itself, a button, the wheel, a touch, a new size, the focus. The systems of `InputPlugin` in `vibe-input` read the reports and write `Keyboard`, `Mouse` and `Touches`. A test sends reports by hand and gets the same input state as a game with a window.

A system of the phase `Input` that reads the time or the reports states `.after(StartOfFrame)`. `StartOfFrame` is the group of the clock and of the system that drops old events. The systems that write what the window reported (the size of the window, keyboard, mouse, touch) are the group `WindowInput`; a system of that phase that has to run after all of them states `.after(WindowInput)`, as the step that loads and removes scenes does.

### Events

An event is a value that says that something happened. A type is declared with `event!` and added to the app with `App::add_event` or `Game::event` ([REQ-CORE-012](../requirements/core/REQ-CORE-012.md)). One system sends it and any number of systems read it:

```rust
use vibe_engine::ecs::{EventReader, EventWriter};
use vibe_engine::prelude::*;

struct Scored(u32);
event!(Scored);

fn score(mut scored: EventWriter<Scored>) {
    scored.send(Scored(10));
}

fn show(mut scored: EventReader<Scored>) {
    for event in scored.read() {
        println!("{} points", event.0);
    }
}

let mut app = App::new();
app.add_event::<Scored>();
app.add_system(score).add_system(show);
app.update();
```

Code that holds the world sends an event with `World::send_event`, and `World::event_count` says how many events of a type are kept.

Every reader gets each event once, whichever phase it is in and whether it runs before or after the sender. A reader that runs before the sender gets the event in the next frame. An event is dropped when every reader has had its turn: at the start of the second frame after it was sent, counting the frames in which the fixed step ran, so that a reader of the fixed step loses nothing.

A system that reads or writes an event type that was not added stops the app at the first update, with an error that names the system and the type.

## Built-in components

| Component | Crate | Meaning |
|---|---|---|
| `Transform` | `vibe-core` | Position, rotation and scale relative to the parent |
| `GlobalTransform` | `vibe-core` | World matrix, written by `propagate_transforms`. Added with `Transform` |
| `Name` | `vibe-core` | Name of the entity |
| `Parent`, `Children` | `vibe-core` | Links between entities, as `Entity` values |
| `EntityId` | `vibe-core` | UUID that stays the same when a scene is saved and loaded |
| `ParentId`, `ChildrenIds` | `vibe-core` | The same links as UUIDs |
| `Camera` | `vibe-renderer` | Projection |
| `PixelArtView` | `vibe-renderer` | Keeps pixel art sharp in the view of the camera ([Sprites](../rendering/sprites.md#a-camera-that-keeps-it-sharp)) |
| `Mesh`, `Material` | `vibe-renderer` | Shape and surface |
| `DirectionalLight`, `PointLight`, `SpotLight` | `vibe-renderer` | Lights |
| `Skybox` | `vibe-renderer` | Sky |
| `TextOnScreen` | `vibe-renderer` | Text at a place on the screen ([Text](../systems/text.md#text-on-the-screen)) |
| `Sprite` | `vibe-renderer` | A picture at the entity, in the 3D world ([Sprites](../rendering/sprites.md)) |
| `SpriteAnimation` | `vibe-engine` | A list of frames that the `Sprite` of the entity plays ([Sheets and Frame Lists](../rendering/sheets.md)) |
| `TextInWorld` | `vibe-renderer` | Text at the entity, in the 3D world ([Text](../systems/text.md#text-in-the-world)) |

The renderer components are described in [Rendering Basics](../rendering/basics.md), [PBR Pipeline](../rendering/pbr-pipeline.md) and [Materials](../rendering/materials.md).

`vibe-physics` defines `RigidBodyType`, `Collider`, `Velocity` and other components. `PhysicsPlugin` adds the systems that copy them to the physics library, step it and copy the results back, in the phase `FixedStep`. See [Physics](../systems/physics.md).

### Transform

`Transform` has three public fields: `position: Vec3`, `rotation: Quat` and `scale: Vec3`. The default is the identity: no offset, no rotation, scale 1.

| Function | Result |
|---|---|
| `Transform::from_xyz(x, y, z)`, `from_position(v)` | Identity at a position |
| `Transform::from_rotation(q)`, `from_scale(v)` | Identity with a rotation or a scale |
| `with_position(v)`, `with_rotation(q)`, `with_scale(v)` | A copy with one field changed |
| `forward()`, `right()`, `up()` | The local -Z, +X and +Y axes in the parent's space |
| `to_matrix()` | The matrix: scale, then rotation, then translation |

There is no `looking_at` on `Transform`. The scene builder has one: see [Rendering Basics](../rendering/basics.md).

## Built-in resources

| Resource | Present | Contents |
|---|---|---|
| `Time` | Always | Frame time |
| `Keyboard`, `Mouse`, `Touches` | Always | Input state for this frame |
| `WindowConfig` | From `run`, or earlier if the game inserts it | Title, size, `resizable`, `vsync` |
| `WindowHandle` | After the window is created | The `winit` window |
| `PendingResize` | From a resize until the renderer handles it | New width and height |
| `RenderConfigResource` | With `Game` | Renderer settings |
| `AmbientLight`, `AmbientGround`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight`, `SceneSmoothing` | If the scene or the game inserts them | Global light, the colour of the ground for the light of the sky, fog, the strength and width of bloom, the colour grading, the film grain and vignette, how fast bounced light changes, and what temporal smoothing keeps |
| `SceneDocument`, `EntityIdMap` | With `Game`, after the scene is spawned | The scene, and the entity for each UUID of every spawned scene |

`InputPlugin` inserts an empty `InputActions`. A game that wants named actions binds them in it and passes the three input resources to each call, as in `actions.pressed("Jump", &keyboard, &mouse, &touches)`.

`Time` has these methods:

| Method | Returns |
|---|---|
| `delta()`, `delta_secs()` | Time since the previous frame, as a `Duration` or as `f32` seconds |
| `elapsed()`, `elapsed_secs()` | Total of all frame times since the start |
| `frame_count()` | Number of frames so far, as `u64` |

The frame time is the measured time, up to `Clock::max_frame` (250 ms by default), as [The clock and the window](#the-clock-and-the-window) says ([REQ-CORE-002](../requirements/core/REQ-CORE-002.md)).

Key names are short: `KeyCode::W`, `KeyCode::Digit1`, `KeyCode::ArrowUp`, `KeyCode::Space`, `KeyCode::ShiftLeft`, `KeyCode::NumpadAdd`. The input resources and their limits are described in [Input](../systems/input.md).

## Hierarchy

A child has a `Parent` component, and its parent has a `Children` component that lists it. A game writes `Parent`; the engine keeps `Children` in agreement with it, whichever way the parent link is written ([REQ-CORE-004](../requirements/core/REQ-CORE-004.md)):

```rust,no_run
use vibe_engine::prelude::*;

let mut world = World::new();
let car = world.spawn(Transform::from_xyz(10.0, 0.0, 0.0));
// With the other components of a new entity.
let wheel = world.spawn((Transform::from_xyz(1.0, 0.0, 0.0), Parent::new(car)));
// Later, for an entity that exists. This refuses a parent that is under the entity.
let light = world.spawn(Transform::default());
world.set_parent(light, car).expect("the car is not under the light");

let under_the_car: Vec<Entity> = world.get::<Children>(car).expect("it has two").iter().copied().collect();
assert_eq!(under_the_car, [wheel, light]);
```

| Operation | What it does |
|---|---|
| `World::set_parent(child, parent)`, `Commands::set_parent` | Gives the child this parent, and takes it from the one it had. An error when one of the two does not exist, when they are the same, or when the parent is under the child; commands write the error to the log |
| `World::remove_parent(child)`, `Commands::remove_parent` | The child is under no entity after it |
| `World::despawn(entity)`, `Commands::despawn` | Removes the entity and every entity under it |
| Putting, replacing or removing `Parent` as a component | The same as the first two, without the check for a cycle |

`Children` can be read and not written. `SceneSpawner` links the entities of a scene through `Parent`.

Two entities can still be made each other's parent by writing the component by hand. The walk of the hierarchy ends then too: the transform system computes each entity once in a run, and writes the case to the log ([REQ-CORE-005](../requirements/core/REQ-CORE-005.md)).

### Switch a branch off and on

A switch can keep the handles of a row of lamps even while they are off.
Leave the row enabled in the scene. Disabling it in the document omits it
entirely when the scene loads.

```rust,no_run
use vibe_engine::ecs::{Active, Entity, With, World};
use vibe_engine::core::{Parent, Transform};

let mut world = World::new();
let row = world.spawn(Transform::default());
let lamp = world.spawn((Parent::new(row), Transform::default()));
assert!(world.start_inactive(row)); // During construction, before the first query.
assert!(world.is_locally_active(lamp));
assert!(!world.is_active(lamp));

world.set_active(row, true);
world.apply_activation(); // A standalone world. An App does this before Input.
let mut lit = world.query_filtered::<Entity, (With<Parent>, Active)>();
assert_eq!(lit.iter(&world).next(), Some(lamp));
```

With an `App`, use `world.set_active(row, false)` or
`commands.set_active(row, false)` to turn the row off before the next Input.
The last request wins. The current frame finishes with the old state.
To start dark even when loading during Input, use `start_inactive` on
the new row in the same spawn batch. Each child keeps its own choice.
A new child inherits immediately. A child moved from another parent
keeps its effective state until the next frame.

Ordinary queries can still find and edit the lamps. Add the `Active`
filter to game systems that should skip them. The engine maintains
`Inactive` itself. A suspended branch leaves the picture and physics
queries. A held sound keeps its place unless displaced. A pressure
plate must check whether its occupant is still active, since suspension
sends no exit event.

### The world transform

Every entity that has a `Transform` has a `GlobalTransform`: the engine adds it with the `Transform`, and a game does not ([REQ-CORE-016](../requirements/core/REQ-CORE-016.md)). `propagate_transforms` writes it in the phase `Derive`, after the logic of the game and before the picture ([REQ-CORE-001](../requirements/core/REQ-CORE-001.md)):

- An entity without a `Parent` gets its `Transform`.
- An entity with a `Parent` gets the world transform of the parent multiplied by its `Transform`. A parent without a `Transform` moves nothing, and what is above it still counts.

The system computes an entity again only when its `Transform` or its `Parent` changed, or that of an entity above it. So a system with `Changed<GlobalTransform>` gets the entities that moved in the world and no others, and a world that stands still costs the search for changes only.

It is `Parent` that says where an entity is. The system goes down through `Children`, which the engine keeps in agreement with `Parent`; a list that is removed by hand from an entity that still has children is put back.

The code that reads the world for the renderer takes the place of every mesh, light and camera from `GlobalTransform`. For a body that physics moves, and what is under it, it then goes back by the part of the last step that the picture is behind ([The drawn pose](../systems/physics.md#the-drawn-pose)). Physics itself does not read `GlobalTransform`: its systems run in `FixedStep`, before `Derive` has computed `GlobalTransform` for the frame, so it multiplies the `Transform`s along `Parent` itself to place a body ([REQ-PHYS-005](../requirements/physics/REQ-PHYS-005.md)). A world without a frame, as that of the headless renderer and of tests, calls `vibe_core::systems::compute_global_transforms(world)` first.

To measure the system: `cargo run --release -p vibe-core --example transform_speed`.

`ParentId` holds the parent's UUID from the scene file, and `ChildrenIds` the UUIDs of the children; the spawner fills both.
