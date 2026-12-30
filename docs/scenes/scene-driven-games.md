# Scene-Driven Games

`Game` is a builder that opens a window, loads one scene and draws it. The scene holds the content. Game logic is Rust code in plugins.

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::renderer::{LampShadows, QualityTier, SunShadows};

fn main() {
    // The sun in the scene casts shadows, so the renderer has to draw them.
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..Default::default()
    };

    Game::new()
        .title("Game From Scene Demo")
        .window_size(1280, 720)
        .scene("examples/game-from-scene/assets/main.vscene")
        .render_pipeline_config(config)
        .run();
}
```

This is the `game-from-scene` example. Run it from the root of the repository with `cargo run -p game-from-scene`.

## Builder methods

| Method | Effect |
|---|---|
| `title(text)` | Window title. Default `"Vibe Game"` |
| `window_size(width, height)` | Window size. Default 1280 × 720 |
| `window_theme(theme)` | The colours of the window's title bar and borders: `WindowTheme::System` (default), `Light` or `Dark`. A game with a dark picture asks for `Dark` ([REQ-CORE-018](../requirements/core/REQ-CORE-018.md)) |
| `scene(path)` | Load the scene from a file when the game starts |
| `scene_embedded(json)` | Parse the scene from a `&'static str`, for example from `include_str!` |
| `scene_document(document)` | Use a `SceneDocument` built in code |
| `world(path)` | Start with a world, opened from the first frame on. See [A world that is loaded in parts](#a-world-that-is-loaded-in-parts) |
| `project(project)` | Start on a project made in the editor: its start scene, its folder as the asset root, its name as the title. See [A game on a project](#a-game-on-a-project) |
| `scene_pack(pack, index)` | Read every scene that is named by a path from a pack of runtime scenes. See [Scenes from a pack](#scenes-from-a-pack) |
| `scene_pack_bytes(pack, index)` | The same, for a pack that is in memory |
| `scene_pack_from(reader)` | The same, for a pack that the game reads through a reader of its own |
| `render_pipeline_config(config)` | Renderer settings. See [Rendering Overview](../rendering/overview.md) |
| `plugin(plugin)` | Add a plugin |
| `resource(value)` | Insert a resource |
| `event::<E>()` | Add an event type, as `App::add_event` does |
| `register_component::<T>(name)` | Let a scene give entities the component `T` under `name` |
| `describe_component(description)` | Describe a component type for the editor, which then offers it. See [Components of the game](../editor/entity-operations.md#components-of-the-game) |
| `write_component_types(path)` | Write the described types into a file, such as `Components.vtypes` of the project |
| `textures(settings)` | How textures are compressed, and where the result is kept |
| `run()` | Start the game. Returns when the window is closed. With the environment variable `VIBE_WRITE_COMPONENT_TYPES`, it writes the described types into the file that the variable names and returns at once ([ADR-0028](../decisions/ADR-0028-game-types-in-the-editor.md)). With `VIBE_BUILD_PACKS`, it writes the packs of its project into the folder that the variable names and returns, or ends the process with the exit code 1 ([ADR-0034](../decisions/ADR-0034-a-build-of-the-project.md)) |
| `assets_named_by_code(names)` | Name assets that only the code of the game names, by their paths against the folder of the project, so that a build has them. See [A build of a project](#a-build-of-a-project) |
| `build_packs(folder)` | Write the packs of the project of the game into a folder: every scene of its content folders, built with the game's component types, every asset that they name, and every asset of `assets_named_by_code`. See [A build of a project](#a-build-of-a-project) |
| `into_app()` | Put the game together and return its `App`, without opening a window |

The builder settings return `Game` so you can chain them. The last call that selects a scene or a world wins. This includes `project` when it supplies a startup scene. Without a starting scene the window opens empty. Use `into_app` to take the assembled app or `run` to start the window loop.

A file path is relative to the working directory, not to the executable. The files that the scene names, such as models and textures, are read against the [asset root](../rendering/basics.md#where-files-are-read-from).

`run` adds `DefaultPlugins` after the game's own plugins, then the system that loads the scene, then the renderer. The default window is resizable. You can supply a [WindowConfig](../architecture/app-and-frame-loop.md) with `Game::resource` before launch.

## A game on a project

A project made in the editor is a folder with a project file, `<name>.vproject`. A game starts on it with `Project::open` and `Game::project`:

```rust,no_run
use std::path::Path;
use vibe_engine::assets::project::Project;
use vibe_engine::prelude::*;

fn main() {
    let project = Project::open(Path::new("demo/project")).expect("the project opens");
    Game::new().project(project).run();
}
```

- `Project::open` takes the folder of the project or its project file. It reads the file and writes nothing ([REQ-ASSET-019](../requirements/assets/REQ-ASSET-019.md)).
- The initial scene is the start scene of the project: `startup.default_scene` of the project file, in the first content folder. With the content folder `Content` and `default_scene = "Scenes/Courtyard.vscene"`, that is `Content/Scenes/Courtyard.vscene`. The editor opens the same file when it opens the project, unless it opens again the scenes that were open in it last ([REQ-ASSET-020](../requirements/assets/REQ-ASSET-020.md)).
- The asset root is the folder of the project, so the paths that the editor writes, such as `Content/Models/robot.glb`, are read as the editor reads them. The title of the window is the name of the project, and the `Project` is a resource for the systems of the game ([REQ-ASSET-021](../requirements/assets/REQ-ASSET-021.md)).
- A project without a start scene leaves the initial scene as it was. A start scene that cannot be read is an `InitialSceneError`, as below.
- Another scene of the project is named in the same way: `project.scene_file("Scenes/Two.vscene")` gives the file for `Scenes::change_to`.

The engine does not look for a project by itself: the game names the folder. The demo game (`demo/game/`) takes it from its first argument, or else the folder of its program when it has a project file, as a build has, or else runs `demo/project` of the repository (`project_beside_program`).

### A build of a project

The editor's File > Build makes the folder `Build/` of the project ([Build and Run](../editor/projects-and-scenes.md#build-and-run)). It holds the program of the game, the project file, the configuration folder and two packs with their indexes, `Scenes.vpack` with `Scenes.vidx`, and `Assets.vpack` with `Assets.vidx`. The program writes the packs itself, with `Game::build_packs`, so that the scenes are built with its own component types ([REQ-ASSET-024](../requirements/assets/REQ-ASSET-024.md)).

`Game::project` on a folder that has all four pack and index files reads every scene and every asset from them, and no file of a content folder ([REQ-ASSET-025](../requirements/assets/REQ-ASSET-025.md)). A scene is in the pack under its path against the folder of the project, such as `Content/Scenes/Courtyard.vscene`; the start scene and `project.scene_file(...)` find it there, because a path in the folder of the asset root is looked up by its path against that folder. A game whose scenes name all its assets needs no code for a build.

A scene that names an asset by an absolute path is built too, with a warning in the Console that names the scene, the entity and the asset. The path is one of the computer that builds: it goes into the build, and on a computer without that path the build fails. Name the asset by its path against the folder of the project.

The pack of assets has the assets that the scenes name: the build reads the components of the engine in every scene, and the fields that your own component types [declare as an asset](../editor/entity-operations.md#components-of-the-game). If the file of such a field is missing, the build fails and names the scene and the entity. It cannot find an asset that only the code names, such as a model that a system spawns or a sound that the code plays by its name, or one in a field of your component that is not declared. The game says these with `assets_named_by_code`, by their paths against the folder of the project, as the code gives them to the engine:

```rust,no_run
# use std::path::Path;
# use vibe_engine::assets::project::Project;
# use vibe_engine::Game;
const COIN: &str = "Content/Models/Coin.gltf";
const WIN: &str = "Content/Sounds/Win.ogg";

# let project = Project::open(Path::new("my-game")).expect("the project opens");
Game::new()
    .project(project)
    .assets_named_by_code([COIN, WIN])
    .run();
```

- The kind of an asset is told by the ending of its name only. A model comes with the pictures that it shows, and a sheet (`.vsheet`) with its picture, as those that a scene names. Every other name is the bytes of its file, and what such a file names is not followed: list those files too.
- A name is the path of a file against the folder of the project, and stays in it. A name that is absolute, or that leaves the folder with `..`, fails the build, also when its file is in the folder: "The name '...', which the code of the game names for the build, is not a path under the folder of the asset root, '...'". A build finds an asset by the text of its name, and only the path against the folder is the same name wherever the build is. Code that joins the folder of the project to a name gives the list the name without the folder. The check reads the text of the name and never the file system: `a/../b.png` is the name `b.png`, and a link in the folder that points out of it is taken, and is in the pack under its name in the folder.
- A scene (`.vscene`) is not named here, and fails the build. The scenes of a build are those of the content folders of the project, and the game reads them from the pack of scenes.
- A name whose file cannot be read fails the build: "The asset 'Content/Models/Coin.gltf', which the code of the game names for the build, cannot be read: ...". The editor shows the line in the Console.
- An asset that the code names and the list does not have is not in the build. The game of the build then fails to load it and says so in its log; the build cannot see it, because the code can make up a name while it runs. Use one constant for the name where the code loads the asset and in the list.
- The names of every call are kept, and they change nothing in a game that does not build.

`Game::build_packs` builds every scene, checks every name and reads every asset before it writes the first pack. A build that fails for a scene, an asset or a name leaves the packs of an earlier build in the folder as they were.

## The scene

The format is described in [Scene Format](scene-format.md). A scene can also be built in code with the entity builder, as in [Rendering Overview](../rendering/overview.md).

The scene is loaded once, before any system of the game runs ([REQ-SCENE-008](../requirements/scene/REQ-SCENE-008.md)). A startup system of the game, added with `App::add_startup_system`, and every system of the first frame find the entities of the scene, whether the plugin was given to `Game` before the scene or after it.

When the scene cannot be read or spawned, the engine writes the error to the log once, does not try again, and inserts the resource `InitialSceneError` with the error ([REQ-SCENE-002](../requirements/scene/REQ-SCENE-002.md)). A panel over the picture tells the player the name of the scene and the reason, until a scene or a world is loaded. A game that sets up no logger writes the same to its error output.

The game goes on with a world that has no entity of the scene. A system can show something of its own and remove the resource, which takes the panel away:

```rust,ignore
fn stop_without_a_scene(failure: OptionalRes<InitialSceneError>) {
    if let Some(failure) = failure.get() {
        eprintln!("no scene: {}", failure.error);
    }
}
```

### More scenes while the game runs

A system loads, removes and changes scenes through the resource `Scenes` ([REQ-SCENE-025](../requirements/scene/REQ-SCENE-025.md)):

```rust,ignore
fn to_the_next_level(mut scenes: ResMut<Scenes>, mut level: ResMut<Level>) {
    // Removes every loaded scene and loads this one, in one step.
    level.request = Some(scenes.change_to(SceneSource::File("levels/two.vscene".into())));
}

fn show_a_failure(scenes: Res<Scenes>, level: Res<Level>) {
    if let Some(SceneState::Failed(error)) = level.request.map(|request| scenes.state(request)) {
        eprintln!("no level: {error}");
    }
}
```

| Function | What it asks for |
|---|---|
| `load(source)` | The scene, next to the scenes that are loaded. Returns the request |
| `load_in_background(source)` | The same scene, read on another thread and put into the world over some frames. Returns the request |
| `change_to_in_background(source)` | A change to the scene that loads in that way. The scenes that are there stay until it is whole. Returns the request |
| `change_to(source)` | Every loaded scene removed and this one loaded, between two frames. Returns the request |
| `remove(request)` | The scene of the request removed |
| `remove_gradually(request)` | Returns true if the engine queued gradual removal of a loaded packed scene |
| `state(request)` | `Waiting`, `Loading` in the background, `Loaded` with the handle of the spawn, `Removing` with that handle, `Failed` with the error, or `Removed` |
| `initial()` | The request of the scene that was given to `Game` |
| `loaded()` | The requests whose scenes are fully loaded |

- The engine does the requests once in a frame, in the phase `Input`, before the systems of the game. So the entities of a scene that was asked for in one frame are there in the next frame.
- A scene is read and spawned whole in that step. A large scene makes that frame long.
- `load_in_background` does not make a long frame, for a scene with a path in a game with a [pack of scenes](#scenes-from-a-pack) ([REQ-SCENE-044](../requirements/scene/REQ-SCENE-044.md)). The scene is read on another thread and put into the world unit by unit, within `WorldLoadSettings::budget` for each frame. A unit is an entity without a parent with everything under it, together with the units that its components name an entity of, and appears whole. The request is `Loading` until the last unit is there, and then `Loaded`, with the world that `load` gives. So a game waits for `Loaded` before it uses the scene. `remove`, and `change_to`, drop a scene that is loading. Without a pack, and for a scene from text or from a document, it does what `load` does.
- To spread removal of a loaded packed scene over frames, call `scenes.remove_gradually(request)`. It returns false for a document, an unfinished load or a request already queued for removal. While `Removing`, surviving units remain visible. Wait for `Removed` before loading that pack entry again. An ordinary `remove` clears the rest at the next request phase.
- `change_to_in_background` is a change that loads in that way ([REQ-SCENE-045](../requirements/scene/REQ-SCENE-045.md)). Unless separately removed, the scenes that are loaded stay whole while the new scene is read and its units appear next to them. When its last unit is there, every scene that was asked for before the change is removed. In a game that draws, the picture of the old scene then stays until the new one has its shaders, its copies on the GPU and its light, and the request is `Loaded` in its first picture. The first scene of a game waits for the same behind a black window. Until then no time passes (`Time::delta` is zero, so do not divide by it), menus answer, and the new scene gets no input and makes no sound. A game that makes the camera of a scene itself makes it when `Scenes::has_taken_over` is true, not when the request is `Loaded`. What a system spawns before `Loaded` is seen and heard, unless it has the mark `Staged` of the request ([ADR-0166](../decisions/ADR-0166-scene-changes-staged-off-the-frame.md), amendment). A scene that is asked for after the change stays. A change that fails removes nothing. The two scenes are in the world together for a time, so the new scene cannot have an entity with the id of an entity of a loaded scene, and the systems of the game see the entities of both. A game that goes from one level to another in the same place can `change_to` a small scene first. Without a pack, and for a scene from text or from a document, it does what `change_to` does.
- A scene that cannot be read or spawned is written to the log once, and the world stays as it was. A change that fails removes nothing.
- An entity that the game made in code stays. So does a scene that the game spawned itself with `SceneSpawner`.
- Two loaded scenes cannot have an entity with the same id. So the same scene cannot be loaded two times next to itself; `change_to` the same scene loads it again.
- The resource `SceneDocument` is the document of the scene that was loaded last. The resources `AmbientLight`, `AmbientGround`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight` and `SceneSmoothing` are those of the last loaded scene that has them. [How long the settings of a scene last](#how-long-the-settings-of-a-scene-last) has the rest.

`Game::into_app` puts the game together without opening a window. A test calls `App::update` on the result to run frames.

After the scene is spawned, two resources are available:

| Resource | Contents |
|---|---|
| `SceneDocument` | The scene as loaded |
| `vibe_engine::scene::EntityIdMap` | The `Entity` for each entity `id` of every spawned scene, and the reverse |

Limits:

- A file is read when it is asked for. A scene file that changes on disk is not loaded again by itself.
- A component type of the game has to be registered before a scene can have it: `Game::new().register_component::<Health>("Health")` ([REQ-SCENE-006](../requirements/scene/REQ-SCENE-006.md)). A name that is not registered is left out with a warning.
- You can [place one scene inside another](scene-format.md#a-scene-inside-a-scene) in format version 3. Loading creates entities at runtime. There is no tool that turns the scene into Rust code.

### How long the settings of a scene last

A scene looks the same whichever scene came before it ([REQ-SCENE-025](../requirements/scene/REQ-SCENE-025.md), criterion 8):

- When a scene is loaded, a setting that it does not have, and whose scene is gone, goes back to what your program had set, or to the default.
- Of two loaded scenes with the same setting, the one loaded last wins. When it is removed, the value of the other comes back at once, as your program left it. When no other scene has the setting, the value stays until the next load of a scene or a world, so the default does not flash between a removal and a load in a later frame.
- A scene that you remove with `remove_gradually` counts as removed from the start, however many frames its parts take.
- An open world counts as a scene here. It keeps its settings through a change of scene, until you close it. You can close it and change the scene in the same frame.
- Set a value of your own for all scenes with `Game::resource`. A startup system runs after the first scene is there, so what it writes over a setting of that scene goes with that scene. So does everything that your program writes into such a resource while a scene has the setting, or between the removal of that scene and the next load.
- Such a resource can go away at a change of scene, when neither the new scene nor your program has the setting. A system that reads one takes `OptionalRes<FogSettings>`, not `Res<FogSettings>`, which stops the game when the resource is missing.

## Scenes from a pack

A shipped game can read its scenes from a pack of runtime scenes in place of text files. The pack is built from the text scenes by `vibe_engine::build_scene_pack_files`, with the component registry of the game.

A game that has only the component types of the engine builds the pack with the program `vibe-scene-pack`, run in the folder in which the game runs:

```text
cargo run -p vibe-engine --bin vibe-scene-pack -- --pack scenes.vpack levels/one.vscene
```

`--help` lists its arguments. A game with component types of its own calls the function from a program of its own, because only the game knows its types.

```rust,ignore
Game::new()
    .scene_pack("scenes.vpack", "scenes.vidx")
    .scene("levels/one.vscene")
    .run();
```

- That line is the only change. The path that the game gives to `scene`, and in `SceneSource::File` to `Scenes`, is the name of the scene in the pack. So the pack is built with the same paths as the game uses.
- No scene file is opened. A scene that the pack does not have fails, with an error that names the scene and the pack.
- A pack that cannot be opened, or that was built with other component types than the game has, is written to the log once. Every scene with a path then fails with that reason. Build the pack again when a component type changes.
- A scene that the game carries itself, with `scene_embedded` or `scene_document`, is spawned from its text as before.
- The resource `SceneDocument` is not there for a scene of the pack: its text is not in the pack. `AmbientLight`, `AmbientGround`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight`, `SceneSmoothing` and `EntityIdMap` are the same.
- `scene_pack_bytes` takes the pack and the index as bytes, for example from `include_bytes!`, to embed them in a desktop executable.

The pack of scenes is another pack than the one of `asset_pack`, which has the models and the pictures.

## A world that is loaded in parts

A scene that is too large to load whole is built as a world: the build step divides it into cells of a grid (`ScenePackSettings::worlds`). A game opens it through the resource `Worlds`, and marks the places that matter with `LoadPoint`:

```rust
use vibe_engine::ecs::{Commands, ResMut};
use vibe_engine::prelude::*;

fn start(mut worlds: ResMut<Worlds>, mut commands: Commands) {
    worlds.open("worlds/town.vscene");
    commands.spawn((Name::new("Player"), Transform::from_xyz(0.0, 1.0, 0.0), LoadPoint));
}
```

- A game that starts with a world names it in `Game` instead: `Game::new().world("worlds/town.vscene")`. Its request is `Worlds::initial()`. Every startup system finds it waiting and no entity of it, with a pack and without one, and the engine opens it from the first frame on, as if the first startup system had opened it. A startup system can spawn the load points. A world that cannot be opened is the resource `InitialSceneError`, as a first scene that fails is ([REQ-SCENE-053](../requirements/scene/REQ-SCENE-053.md)). A game that starts with a world has no initial scene. With the scene of Play in the editor (`VIBE_START_SCENE`), the game starts on that scene and opens no world.
- An open world has its always loaded part in the running world, and the cells that are near a load point. `Worlds::state` says what became of the request, and `Worlds::cells` what is loaded.
- The always loaded part has what the place of an entity does not decide: an entity with the component `"AlwaysLoaded": {}` in the scene, with everything under it; an entity with a `DirectionalLight` or a `Skybox`; an entity that carries a setting of the scene, such as `AmbientLight`; and an entity that is too large for the grid. A component type of the game does as a `DirectionalLight` does when the game says so: `Game::always_loaded_component::<Weather>()`.
- An entity with the component `"InLayer": { "name": "after the fire" }` in the scene belongs to that layer, with everything under it. The content of a layer has a place and is built into cells of its own. A layer is off until the game turns it on: `worlds.turn_layer_on(world, "after the fire")`, with the request that `open` gave, and `turn_layer_off`. `Worlds::open_with_layers` opens a world with layers on from the start. While a layer is on, its content is loaded and removed with the cells, and `Worlds::layer` says whether it is loaded. A layer that is turned off is gone before the systems of the next frame run.
- Loading does not stop a frame. The always loaded part and each cell are read on another thread, and then put into the running world unit by unit, within a budget of time for each frame: `WorldLoadSettings::budget`, 2 milliseconds unless the game changes it. A unit is an entity with everything under it, and appears whole. So a world is `WorldState::Waiting` for some frames before it is `Open`, and a cell is `CellState::Loading` before it is `Loaded`.
- `Worlds::is_ready` says whether the world is open, no cell is loading and the engine has checked all enabled layers and any retry requests. A game waits for it before it shows a place, for example behind a loading screen.
- A failed cell alone does not delay readiness. To try it again, call `worlds.retry_cell(world, cell, None)` for content outside layers or pass `Some("after the fire")` for that layer. Only `Ok(true)` clears a failure and holds readiness until at least the next cell check. The engine reads the cell again when the game needs it.
- The resource `WorldLoadSettings` has the two distances: a cell is loaded when a load point is nearer than `load_distance` to the box around its content, on the ground, and removed when none is nearer than `load_distance` and `remove_margin` together. A cell of each level of the grid has twice the distances of the level under it.
- Units appear at one point of the frame, before the systems of the game run. A cell that no load point is near any more before it is loaded is dropped.
- A cell that is removed takes its entities with it. An entity that the game made in code stays. A cell that is loaded again is as the build made it: what the game changed in it is not kept.
- Gradual removal shares the budget with loading ([REQ-SCENE-054](../requirements/scene/REQ-SCENE-054.md)). Removal goes first when both are ready, then they alternate, even across frames. With a zero budget, one ready unit enters or leaves per frame. A unit can still take longer than the budget.
- A cell in `CellState::Removing` finishes draining even if a point returns. Only renewed demand holds up readiness. The engine checks the load distance again in the frame after the last unit leaves.
- `Worlds::close` of a packed world removes cells before the always loaded part. During `WorldState::Closing` the game can query surviving entities. A new opening of that entry waits for the frame after `Closed`. Closing the waiting request cancels it. Text worlds still close in one step. `Scenes::change_to` does not close a world.
- A game without a pack of scenes opens the world from its text file. The whole scene is then loaded in one frame, and load points have no effect. So a game runs without a build while it is made.

## How large a unit is

A world, and a scene that is loaded in the background, is put into the running world unit by unit. A unit appears whole in one frame. It is an entity without a parent in its part, with everything under it, joined with each unit of which one of its components names an entity. One large unit therefore makes one long frame, whatever the budget is. The engine does not divide a unit and does not limit its size.

The build reports the units of each part ([REQ-SCENE-055](../requirements/scene/REQ-SCENE-055.md)). `ScenePackReport::units` has one `PartUnits` for each scene, for the always loaded part of each world and for each of its cells, in the order of their names in the pack. Each one gives:

- the number of units and of entities, and the size of the largest unit;
- the trees of the first of the largest units, in `largest_unit`: each with its root and the number of entities under it;
- each reference that joins two of those trees.

An entity of an instance is named with its derived id and with the ids on the way to it (`source_ids`), so two instances of one scene can be told apart. A game with component types of its own prints the report from the program that builds its pack:

```rust,no_run
# use std::path::Path;
# use vibe_engine::scene::SceneSources;
# use vibe_engine::{build_scene_pack_files, component_registry, ScenePackError, ScenePackSettings};
# fn main() -> Result<(), ScenePackError> {
# let scenes = ["levels/yard.vscene"];
# let (sources, registry) = (SceneSources::files(), component_registry());
# let settings = ScenePackSettings::default();
# let (pack, index) = (Path::new("scenes.vpack"), Path::new("scenes.vidx"));
let report = build_scene_pack_files(&scenes, &sources, &registry, settings, pack, index)?;
for part in &report.units {
    println!("{}: units {}, entities {}, largest {}", part.entry, part.units, part.entities, part.largest);
    let Some(largest) = &part.largest_unit else { continue };
    for root in &largest.roots {
        println!("  tree {}: entities {}", root.entity.name, root.tree);
    }
    for join in &largest.joins {
        println!("  {} names {}", join.from.name, join.to.name);
    }
}
# Ok(())
# }
```

The program `vibe-scene-pack` prints the same for each scene, with the ids, when it is given `--units`. Without it, its output is as before.

### An example

A yard has two trees. One is a house with a door and a window, and the other is a shed with a key. The door has a component of the game, `Lock { key: EntityRef }`, that names the key. The report of the yard is:

```text
levels/yard.vscene: units 1, entities 5, largest 5
  tree House: entities 3
  tree Shed: entities 2
  Door names Key
```

The house and the shed appear in one frame, because the lock names the key. Suppose the door needs the key only when the player uses it. The game can then find the key at that moment, by its `Name` or through `EntityIdMap`, and the scene does not need the lock. Without the lock the report is:

```text
levels/yard.vscene: units 2, entities 5, largest 3
  tree House: entities 3
```

Keep a reference that the game needs in the frame in which the two entities appear. A reference that the game needs later can join two trees that need not appear together.

### Measuring a unit

The number of entities does not give the time a unit takes. The components of a unit cost different amounts of time: a body of the physics costs more than a name. A small unit can therefore be slow, and a unit that starts near the end of the budget makes the frame longer than the budget. Measure on the machines that the game is made for:

1. Make a release build of the game. Use a scene or a cell that has the largest unit of the report, with the components that make the unit expensive and with the references that join it.
2. Set `WorldLoadSettings::budget` to zero. One unit then appears in each frame.
3. Use a profiler to measure the time of the frame in which the unit appears. Measure the placing of the unit itself, with the work that the engine does for it. Repeat the measurement several times.
4. Compare those times with the budget that the game will use, and leave time in the frame for the rest of the game's work. Measure the removal of a cell separately.
5. Make the unit smaller where it is too large:
   - put parts that do not depend on each other under roots of their own;
   - remove references that join trees without need;
   - keep the references that the game needs.
6. Measure again when the components, the content or the target machine change.

A scene that the game loads in the foreground is put into the world whole, in one frame, whatever the size of its units.

## Game logic

A plugin adds systems, and the systems find the scene's entities by `Name` or through `EntityIdMap`:

```rust,no_run
use vibe_engine::prelude::*;

/// Moves the cube called "RedCube" up and down.
fn bob(time: Res<Time>, mut query: Query<(&Name, &mut Transform)>) {
    for (name, mut transform) in &mut query {
        if name.as_str() == "RedCube" {
            transform.position.y = 0.5 + 0.25 * time.elapsed_secs().sin();
        }
    }
}

struct BobPlugin;

impl Plugin for BobPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(bob);
    }
}

fn main() {
    Game::new()
        .scene("examples/game-from-scene/assets/main.vscene")
        .plugin(BobPlugin)
        .run();
}
```

The engine has few ready-made behaviours. A `CharacterController` from the scene file walks, climbs, falls and jumps as the game asks ([Characters](../systems/physics.md#characters)), and `FlyCameraPlugin` moves the camera with the keyboard and turns it with the mouse. There is no trigger zone.

Entities can also be created while the game runs. An entity with a `Transform`, a `Mesh` and a `Material` is drawn; no marker component is needed. See [Entity Component System](../architecture/ecs.md).
