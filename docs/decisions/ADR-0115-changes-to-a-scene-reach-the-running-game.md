# ADR-0115: An edit of the scene during Play reaches the running game through the channel, value by value, and the build of the engine is made shorter in the profile

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-15, with every recommendation of the questions at the end. Steps 1 to 7 are #920 to #926 |
| Date | 2026-12-15 |
| Serves | Issue #864 (study), asked with [ADR-0076](ADR-0076-play-in-the-viewport.md). Would change what Play does with the scene ([ADR-0033](ADR-0033-play-starts-the-program-of-the-game.md), "Play" and "Stop"; REQ-EDITOR-029, REQ-EDITOR-044) |

## Context

The maintainer asked, with ADR-0076: build time is a problem in general. With Play in the Viewport built, how does a change made in the editor to a scene (moving an entity, a value of a component, a material, a light, adding or removing an entity) reach the running game at once, without building the project and without starting Play again?

What exists, checked on `develop` at e3c8e6e9:

- **Play keeps a copy of the scene and refuses every change until Stop**, which puts the copy back (`crates/vibe-editor/src/session/play.rs`, REQ-EDITOR-029, REQ-EDITOR-044). The Inspector is drawn disabled (`shell/inspector.rs`), the gizmo is not drawn (REQ-EDITOR-025), a dropped model is refused (REQ-EDITOR-030), and the scene tabs are disabled (REQ-EDITOR-036).
- **The game runs in its own process** (ADR-0028), started on the scene that Play wrote into `.vibe/Play/` (ADR-0033). With Play in the Viewport it reads the editor's messages on the channel of ADR-0103 and ADR-0112 (`ToGame`: `Size`, `Input`, `Taken`, `Shown`, `Stores`, `Refused`), and applies each to its world between two frames, before `App::update` (`Player::apply`, `crates/vibe-engine/src/editor_channel/play.rs`). With the preference "Play in a Window" there is no channel.
- **An edit is a command on the `SceneDocument`** (`crates/vibe-editor/src/commands/`): create, delete, rename, reparent, move in the order, paste, add an asset, a drag of the gizmo, and `SetEntityValuesCommand`, which sets the whole values of one or more entities (enabled, transform, tags and components, `EntityValues`).
- **An entity has the same id in the editor and in the game.** Each entity of a scene file has a UUID. The spawner gives each spawned entity the component `EntityId`, and the world's `EntityIdMap` maps every id of every spawn to its entity and back (REQ-SCENE-023, `crates/vibe-scene/src/id_map.rs`). An entity inside an instance gets an id derived from the id of the instance and its ids in its source files (`derived_id`, a UUID of version 5, `crates/vibe-scene/src/instances.rs`), which the editor computes the same way. So the id that the editor has for an entity names that entity in the game, with no new map. Entities that the game spawns itself are not in the map, unless it spawned them from a scene.
- **The scene crate can change an entity in place.** `SceneSpawner::update_entity` puts the name, transform, parent, tags and components of an `EntityData` on an entity, through the registry; it adds and replaces components and removes none. `spawn_entities_of_part` spawns entities into a spawn that exists, with parents among the entities that are there (`crates/vibe-scene/src/spawner/entities.rs`). The registry has, for each type, a function that writes a component of the world as JSON; nothing calls it yet (`ComponentInfo::serializer`).
- **The systems follow changes of components.** Physics moves a body or a collider whose `Transform` was changed by someone else than the simulation, and follows changes and removals of `RigidBodyType` and `Collider` (`crates/vibe-physics/src/changes.rs`, `sync.rs`, REQ-PHYS-004). The handles of assets follow changes of `Material`, `Mesh`, `Sprite`, `Skybox` and the other components that name files (`crates/vibe-engine/src/asset_handles.rs`). The renderer reads the lights, the materials and the cameras from the world each frame. The game applies a changed `RenderConfigResource` at its next frame (`draw`, `crates/vibe-engine/src/render/setup.rs`). The ambient light and the fog of a scene are resources.
- **The editor's own Viewport** (`SceneRenderer::show`, `crates/vibe-engine/src/render/scene_renderer.rs`) moves the entities when only transforms changed, and spawns the whole scene again for any other change.
- **Assets are read once.** A file that changed on the disk is not read again (`crates/vibe-engine/src/asset_loading.rs`); the renderer keeps the GPU copy of a model by its `AssetId`. No crate that watches files is in `Cargo.lock`; the build in the background of ADR-0114 (issue #862, pull request #904 in review) looks at the times of the game's sources twice a second.
- **The renderer's shaders are in the program**: 43 files of `crates/vibe-renderer/src/shaders/`, included with `include_str!` in 76 places. A change of a shader is a build of `vibe-renderer` and of the crates above it.
- **The dev profile** (root `Cargo.toml`): the workspace's crates at `opt-level = 1` with `debug = "line-tables-only"`; every dependency at `opt-level = 2` without debug information. `lto` is not set, so each crate at an `opt-level` above 0 is optimised across its codegen units with ThinLTO inside the crate (rustc's default, `-C lto` not given). The toolchain is Rust 1.100.1; the linker is the system's (`cc`, Apple `ld`, project version ld-27200, of Xcode with clang 21).

### Measurements of the build

On the M5 (10 cores: 4 performance and 6 efficiency, 32 GB), in a worktree of this branch with its own `target`, `cargo build -p vibe-demo` in the `dev` profile, as Play and the build in the background run it. The machine was shared with other sessions that built and ran the engine; the load average is given with each number. A change is one function added to the end of a file (`pub fn vibe_probe_N() -> u64 { N }`, a new `N` each run), as ADR-0076 measured, or a comment added to the end of a shader. The scripts and every run are in the note of the study, `devlog/research/study-build-time.md`; the files were put back afterwards.

**Today's profile.**

| Change | Crates compiled | Time (3 runs) | Load |
|---|---|---|---|
| Nothing | 0 | 0.16, 0.18, 0.20 s | 7 |
| `demo/game/src/main.rs` | the program | 0.52, 0.53, 0.59 s | 7 |
| `demo/game/src/lib.rs`, the game's code | the game and the program | 0.68, 0.70, 0.88 s | 7 |
| `crates/vibe-engine/src/lib.rs` | `vibe-engine`, the game, the program | 3.09, 3.49, 4.32 s; 3.15 to 3.55 s at a load of 35 | 7 |
| `crates/vibe-renderer/src/lib.rs` | `vibe-renderer`, `vibe-scene`, `vibe-engine`, the game, the program | 2.20, 2.21, 2.31 s; 2.62 to 2.80 s at a load of 31 | 7 |
| A shader, `fxaa.wgsl` | the same four and the program | 2.14, 2.17, 2.17 s; 2.34 to 2.42 s at a load of 29 | 7 |
| Every crate, nothing built yet | 308 | 99.5 s; 81 s when built again for the linker of the measurements below | 6 to 22 |

ADR-0076 measured 4.5 s for `vibe-engine` and 17.0 s for `vibe-renderer` at a load of 100 to 300; the same changes take 3 s and 2 s on a machine at a load of 7 to 35. Play after a change of the engine costs those seconds and the start of the game, 0.76 to 1.04 s to the first picture (ADR-0103), unless the build in the background of ADR-0114 finished it before Play.

**Where the time goes.** From `-Z time-passes` (on the stable compiler with `RUSTC_BOOTSTRAP=1`, at a load of 18 to 20), and from Cargo's `--timings`:

- **The link is not what takes the time.** The program of the demo is 47.6 MB; the system's linker links it in 0.19 s (5 runs, 0.188 to 0.194 s), out of 0.46 s for the program's crate. The linker of LLVM that comes with the toolchain (`ld64.lld`, through `cc --ld-path`) takes 0.29 s (4 runs, 0.287 to 0.294 s, after a first of 0.73 s): slower than the system's.
- **ThinLTO inside a crate is most of a change of `vibe-engine`**: of 3.2 to 3.4 s for the crate, 2.5 to 2.6 s are `LLVM_thinlto`; type checking, borrow checking and the metadata take 0.3 s; the code of the changed function itself 0.1 to 0.2 s. ThinLTO reads and optimises all the crate's codegen units again, whatever changed.
- **A change of `vibe-renderer` or a shader is a chain**: `vibe-renderer` (0.7 to 2.0 s), then `vibe-scene` (0.4 to 0.7 s), then `vibe-engine` (0.9 to 1.1 s), then the game and the program (0.6 s). Each waits for the one before; the crates above are compiled again although their code did not change, because Cargo compiles every crate that depends on a crate that changed.
- **A build of everything** is spent in the dependencies: `naga` 33 s, `image` 30 s, `wgpu-core` 29 s, `ravif` 27 s, `rapier3d` 24 s, the ECS library 24 s; the engine's own crates take 14.7 s (`vibe-engine`), 13.9 s (`vibe-renderer`), 12.3 s (`vibe-assets`) and 9.2 s (`vibe-scene`). It happens after a change of the toolchain, of `Cargo.lock` or of a flag of every crate.

**Other settings**, each in a target folder of its own made from a copy of the one above, through environment variables (no file of the repository changed):

| Setting | All crates again | `vibe-engine` | `vibe-renderer` | A shader | The game | Load |
|---|---|---|---|---|---|---|
| Today's profile, again | — | 3.15 to 3.87 s | 2.58 to 2.80 s | 2.34 to 2.73 s | 0.71 to 0.98 s | 13 to 39 |
| `lto = "off"` (`CARGO_PROFILE_DEV_LTO`) | 81.6 s | **1.40 to 1.45 s** | 2.12 to 2.18 s | 2.11 to 2.17 s | 0.72 to 0.73 s | 16 to 21 |
| `opt-level = 0` for the workspace's crates | 12.7 s (11 crates) | 1.44 to 1.70 s | 2.23 to 2.36 s | 2.16 to 2.24 s | 0.82 to 1.02 s | 10 to 12 |
| No debug information in the workspace's crates | 20.3 s (11 crates) | 2.70 to 2.99 s | 2.65 to 2.75 s | 2.25 to 2.49 s | 0.82 to 0.85 s | 9 |
| The parallel front end, `-Z threads=8` | 142.7 s | 2.43 to 3.27 s | 2.42 to 2.94 s | 2.13 to 2.74 s | 0.74 to 1.23 s | 44 to 62 |
| Generic code shared between crates, `-Z share-generics=y` | 87.3 s | 1.98 to 2.39 s | 2.05 to 2.12 s | 2.07 s | 0.77 to 0.81 s | 24 to 28 |
| The engine as one dynamic library, in a copy of the sources | 104.9 s | 6.23 to 7.42 s | 3.90 to 5.20 s | 3.72 to 3.86 s | 0.79 to 0.87 s | 12 to 19 |
| The Cranelift backend for the workspace's crates, LLVM for the dependencies (nightly) | 91.4 s | 1.45 to 1.48 s | 2.34 to 2.62 s | 2.57 to 3.27 s | 0.83 to 1.04 s | 15 to 17 |

- `lto = "off"` takes ThinLTO away and halves a change of `vibe-engine`; it keeps `opt-level = 1`. It does not shorten the chain of a change of `vibe-renderer`. What it costs the speed of the game is not measured here; it is to be measured with the frame times of the demo before the profile changes.
- `opt-level = 0` for the workspace's crates gives the same as `lto = "off"` (it has no ThinLTO either) and makes the engine's own code slower: the renderer's work on the CPU, the extraction of the scene and the physics' systems.
- The `-Z` flags need a nightly compiler, or `RUSTC_BOOTSTRAP=1`, which Cargo counts as a change of every crate. The parallel front end gave nothing on a loaded machine; sharing generic code shortened a change of `vibe-engine` by about a second.
- **The engine as one dynamic library** (a crate of the kind `dylib` that the game links, which takes `vibe-engine` and every crate below it, and the standard library, into one `.dylib`) makes the link of the program shorter, 0.10 s against 0.19 s, but every change of the engine then links the library too, 0.29 to 0.38 s, after its own crate of 1.3 to 1.6 s. A change of the game is not shorter (0.79 to 0.87 s), and a change of the engine is twice as long. It pays where the linker is slow; the system's linker on macOS is not.
- **Cranelift** gives what `lto = "off"` gives for `vibe-engine` and nothing more; it needs the nightly compiler and a component of it, and on macOS a panic cannot unwind with it (`panic = "abort"`), so a panic ends the game without the editor's message of what failed. The demo built with it ran and drew the Courtyard.

### Measurements of a change through the channel

A message of the channel reaches the other process in 0.02 ms (median, ADR-0076), and the game applies it before its next frame. An edit sent as a message is in the next picture of the game, one or two frames after the edit (17 to 33 ms at 60 Hz). Starting Play again costs 0.76 to 1.04 s to the first picture when nothing is to be built (ADR-0103) and the build before it, and the game begins again from the start of its scene. Spawning the Courtyard, 55 entities, took 30 ms (ADR-0076).

### What can change without a build

Today nothing reaches the running game: Play refuses every change. What the engine has would carry these:

| Change | Can reach the running game without a build | How |
|---|---|---|
| The transform of an entity | Yes | its `Transform`; physics moves the body (REQ-PHYS-004) |
| A value of a component of the engine: a light, a material, a camera, a collider, a sound | Yes | the component, through the registry; the systems that follow changes take it |
| A value of a component of the game | Yes, for a type that the game registered | the same: the program has the type, and the editor writes its data as JSON (ADR-0028) |
| Enabled, name, tags, parent of an entity | Yes | the components of the scene crate |
| A material's picture or a model named by another file | Yes | the component changes its path; the handle follows |
| An entity added or removed, an instance added | Yes | spawned into the spawn of the scene, or despawned with its children |
| The ambient light and the fog of the scene | Yes | the resources of the scene's settings |
| The render settings of the project (`Config/Rendering.json`) | Yes | `RenderConfigResource`, which the game applies at its next frame |
| A picture, a model or a sound changed on the disk under the same name | Not today | the game would read it again and replace its copy (option 5) |
| A shader of the engine | Not today | a build; option 7.4 reads it from the sources in development |
| A component type that the game does not have, a changed type, a changed system | No | the code of the game: a build and a new start of Play |
| Other files of the project that a game reads at its start, such as the demo's key bindings | Not without the game's help | a message could tell the game to read them again |

### How shipped editors do it

- **The game in the editor's process.** The Inspector changes the running objects directly; the play world is a copy of the edited one, so the edited level is not touched.
- **The game in its own process**, as here. The editor sends each edit of the open scene to the running game over its debugging connection, on by default: set a property of the node at this path, create a node, remove a node, put an instance of a scene, reparent, duplicate. The path is inside the edited scene, and the game applies the edit in every instance of that scene file that it has, so that one edit reaches all of them. The edits are edits of the scene: they stay after the game ends. A separate tree shows the running game's own objects, and a change there changes the game. A saved script is reloaded in the running game, also on by default.
- **Changes during play by an editor whose game is in its process** are thrown away when play ends, which the editor's documentation says, with a tint of the whole editor as a reminder; one of them offers, in its simulation mode, to keep the changed properties of an object in the edited level. For code changed during play, the user chooses in the preferences between compiling and continuing, compiling after play, and stopping play to compile.
- **Assets** are read again when their file changes or is imported again: an editor tells its running game which files were imported again, and the game reads those it has; an engine without an editor watches the files in development, off by default. One of them spawns a scene again, entity by entity, when its file changes, and calls that heavy.
- **Code.** A language run by a virtual machine reloads its scripts, with the objects' data kept by serialising them. Native code is patched into the running process, function by function; a change of the layout of a type cannot be patched without making the objects again, and the editors offer to compile during play, after play or by stopping play. For Rust, reloading a dynamic library has the limits of ADR-0076 ("Running the game in the editor's process": no stable ABI, statics per copy, `TypeId` that can differ between builds, no unloading on macOS), and patching through a table of functions is experimental and crashes on a change of a layout.
- **The build.** An engine in Rust builds itself as one dynamic library in development so that a change of the game links less (not for shipping), recommends a faster linker where the system's is slow and says that the system's linker on macOS is as fast, and offers the Cranelift backend (which, it warns, can crash on macOS) and shared generic code on a nightly compiler. Its patching of running code covers systems of the ECS only, in the program's crate, and not a system whose parameters change.

## Options considered

### 1. What an edit carries to the game

1. **The values that changed.** After each change of the scene the editor compares the scene before and after, entity by entity by id, and sends: the entities added, with their data and parents; the ids removed; and for an entity that changed, each part that changed: enabled, name, parent, tags, each of position, rotation and scale, each component set (its name and the fields that changed, as a JSON merge patch, RFC 7386) and each component removed. The game puts exactly those values on the entity of the id. What the game changed elsewhere stays.
2. **The whole entity.** The editor sends the `EntityData` of each entity that changed; the game puts it on the entity with `SceneSpawner::update_entity`. Little code, but it overwrites everything of the entity: a body that physics moved jumps back to where the scene has it when the user changes its colour, and a door that the game opened closes.
3. **The whole scene.** The game removes its spawn of the scene and spawns the document again, as the editor's Viewport does for any change but a move. 30 ms for the Courtyard, but every change starts the scene's state again: positions, the game's own changes, the entities that it spawned under the scene's.
4. **The editor's commands.** The commands would be serialised and run in the game. They are written for the `SceneDocument`, not for a world, and the game would follow the editor's undo model.

### 2. How the game finds the entity

1. **By the id of the scene,** through `EntityIdMap`; an entity of an instance by its derived id. It exists, and it is the same in every run.
2. **By a path of names.** Names are not unique, and the game can rename.
3. **By the entity of the ECS.** The editor does not know it, and it differs in each run.

### 3. Which wins: the edit or what the game changed

1. **The edit, for the values that it changes,** and the game for every other value. Moving an entity puts it where the user put it; changing its light leaves its position where physics put it.
2. **The edit, for the whole entity** (option 1.2).
3. **The game, for every entity that it changed.** The game would have to track what it changed; an edit that does nothing is a surprise.

An entity that the game removed is not there: the edit does nothing to it, and the Console says so once for each entity. Entities that the game spawned are not in the scene; no edit reaches them.

### 4. What happens to the edits at Stop

1. **They are edits of the scene.** During Play the Hierarchy, the Inspector and the gizmo change the scene as while editing: each change is an undo step, marks the scene unsaved, and is sent to the game. Stop keeps them; Undo takes them back. The running game is a view of the scene being edited. Changing the game's own values, those that the game changed and the entities that it spawned, needs a view of the game's world in the editor (option 6) and changes only the game: those changes are gone at Stop unless the user keeps them with a command that writes them into the scene.
2. **They are thrown away at Stop,** as today: Play keeps the copy and Stop puts it back. A command "Keep" for an entity or a component copies its values into the copy. The user who tunes a light while playing loses the tuning unless he remembers to keep it.
3. **Stop asks**, with the list of the entities changed during Play. A dialog at every Stop.

### 5. Assets that changed on the disk

1. **The editor tells the game.** The editor looks at the times of the files of the project's content (as the build in the background looks at the sources, ADR-0114) or knows of an import; it sends the path of a file that changed; the game reads it again into the same handle and the renderer replaces its GPU copy. Only for a game in the editor's Viewport.
2. **Every game watches its files** in development builds. A crate that asks the system (a change of `Cargo.lock`), or a look twice a second in every game.
3. **Not now**: Play again.

### 6. The game's values in the editor

1. **The game sends the values of the entities that the editor shows**, written by the registry's serializer, and the Inspector shows them beside the scene's, with a command that keeps a value or an entity in the scene. Needs a message for each selection and frame rate limits.
2. **Not now.**

### 7. A change of code

1. **A shorter build**: the profile (the table above), and the build in the background (ADR-0114), which starts the build before Play.
2. **Reloading the game's code as a dynamic library** into the running game. The game keeps its process, so a crash is not the editor's; but the limits of Rust above hold for every type that the old and the new code share, and macOS keeps every old copy loaded.
3. **Patching the running game function by function.** Experimental; a change of a layout crashes; it needs a tool of its own to build the patches.
4. **Reading the shaders from the sources in development.** A program built in the `dev` profile, started by the editor with a variable that names the folder of the shaders, reads each shader from there and makes its pipelines again when a file changes; a shipped game keeps the shaders that are in the program. A change of a shader then needs no build.
5. **A scripting language** for the game's systems. A decision of its own, outside this study.

## Decision

Accepted by the maintainer on 2026-12-15 as proposed: option 1 for what an edit carries, option 1 for how the game finds an entity, option 1 for which wins, option 1 for Stop, option 1 for assets, option 1 for the game's values as a later step, and options 1 and 4 for code. Not 7.2 and 7.3: the risks of ADR-0076 hold for every game, and the edits of a scene, which are what changes most often, need no code.

- **A new message `ToGame::Edit`** carries the changes of one undo step, in the form of option 1.1, with the scene's id: `Added` (entities, with the instances they put in), `Removed` (ids), and `Changed` (an id and its parts). Version 3 of the channel. The game applies an `Edit` between two frames, as it applies `Size`, through the registry of the scene crate: set and remove a component by name, spawn into the spawn of the scene of Play, despawn with the children. A part that the game cannot use (a type it does not have, data it cannot read) is a warning on its output, which the Console shows; the rest of the edit applies.
- **Undo, Redo and a gizmo drag** send their changes in the same way: a drag sends the transform at each frame of the drag.
- **Play keeps the scene editable** (option 4.1): REQ-EDITOR-029, REQ-EDITOR-044 and the requirements that refuse changes in play mode (REQ-EDITOR-025, REQ-EDITOR-030) change. The scene tabs stay locked to the scene of Play. The frame of play mode (REQ-EDITOR-102) says that edits reach the game.
- **How the user chooses.** The edits of one Play are kept at Stop by default. Edit > Undo Changes Made During Play takes all of them back in one step after Stop. The preference "Keep Edits Made During Play" (`play.keep_edits`, on by default, in the Settings menu of the top bar beside "Play in a Window") turned off makes Stop put the scene back as today.
- **Settings**: the scene's ambient light and fog travel in `Edit` as settings of the scene; a change of the project's render settings sends `ToGame::RenderChoices`, which the game puts into `RenderConfigResource`.
- **Restart Scene**: a command that sends `ToGame::Restart` with the scene as it is; the game removes the spawn of the scene and spawns it again, in 30 ms and not the second of a new Play. The game's resources and the entities that it spawned itself stay; the scene's own state starts again.
- **Assets**: the editor looks at the times of the files of the project's content twice a second while a game plays in the Viewport, and sends `ToGame::AssetChanged` with the path; the game reads the file again into the same handle, and the renderer drops its GPU copy of the asset.
- **The build**: `lto = "off"` in the `dev` profile, once the frame times of the demo show what it costs; the shaders read from the sources in development (option 7.4). Not the engine as a dynamic library, not the linker of LLVM, not Cranelift, not the parallel front end: each was measured above and gives nothing that `lto = "off"` does not, or makes a change longer.

The work in steps, each its own issue and pull request (#920 to #926 in this order). Steps 1 to 5 need no build when the scene changes; steps 6 and 7 make a build shorter:

1. **Edits during Play** of transforms, values of components, enabled, names and tags: the message, the comparison in the editor, the application in the game, Play that keeps the scene editable, and the choice of the user at Stop.
2. **Entities added and removed** during Play, parents and instances among them.
3. **The settings**: the scene's ambient light and fog, and the render settings of the project.
4. **Restart Scene.**
5. **Assets read again** when their file changes.
6. **`lto = "off"` in the `dev` profile**, with the frame times of the demo before and after (a change of the root `Cargo.toml`, its own issue).

   *Done (#925), with one codegen unit for each dependency.* Cargo applies `lto` to every crate of a profile and refuses it in `[profile.dev.package]`, so `lto = "off"` also took ThinLTO from the dependencies: the demo did 3.3 to 3.8 % more CPU work in a frame of the Courtyard, and the editor 5.2 to 5.6 % more, in instructions retired per frame. With `codegen-units = 1` for the dependencies (`[profile.dev.package."*"]`), each is optimised as a whole without ThinLTO, and the work of a frame is what it was: 0.0 % (Courtyard), −0.7 % (Room) and +1.4 % (editor), within the spread of ±3 % between rounds. The time between frames did not change beyond its noise; it is held by vertical sync at 16.7, 33 or 50 ms, whichever the GPU's other users allow. A change of `vibe-engine` builds in 1.35 s instead of 2.93 s (medians of 5, at a load of 30 to 37), of `vibe-renderer` in 2.28 s instead of 2.43 s, a shader in 2.26 s instead of 2.44 s, the game in 0.68 s instead of 0.73 s. A build of every crate takes 82 to 105 s instead of 110 to 117 s, with 30 % less CPU time. Method and every run: `devlog/research/study-build-time.md`, "Step 6".
7. **Shaders from the sources** in development.

Later, each its own study: the game's values in the editor with a command that keeps them (option 6); edits that reach a game in its own window (it would connect to the channel for the edits only); edits of a scene that the game put in as an instance, which reach every instance.

## Consequences

- A change of a value, a transform, a light, a material or an entity is in the game's next frame, with no build and no new start. The game's state stays, but for the values that the user changed.
- The scene is edited during Play as while editing. The user who expects play mode to throw his edits away finds them kept, and takes them back with Undo; the frame of play mode says it.
- The editor compares the scene before and after each change, as the Viewport already does for its moves; a drag compares the dragged entities only.
- The channel gets version 3 and four messages; a game built with version 2 is refused by the editor, as before, and is built again by Play.
- A change of code still costs its build: about 0.7 s for the game, 1.4 s for `vibe-engine` with `lto = "off"`, 2 s for `vibe-renderer` or a shader (no build with step 7), and the start of the game. The build in the background starts it before Play.
- The game's values in the editor, keeping them in the scene, and reloading code are not given by these steps.

## Questions for the maintainer

Answered on 2026-12-15: yes to each recommendation below.

1. **Edits made during Play stay in the scene at Stop** (option 4.1), or are thrown away as today (4.2)? Recommended: 4.1. The game runs in its own process and the editor edits the scene, not the game; a tuning that vanishes at Stop is work lost, and the editors that throw edits away tint themselves so that the user remembers it. The user who wants them gone has one Undo step and the preference below.
2. **An edit wins for the values that it changes**, and the game keeps the rest (option 3.1)? Recommended: yes; the whole entity (3.2) makes a body jump back when its colour changes.
3. **`lto = "off"` in the `dev` profile** if the frame times of the demo do not get worse by more than a few percent? Recommended: yes; it halves a change of `vibe-engine`.
4. **Shaders read from the sources in development** (option 7.4)? Recommended: yes, as step 7.
5. **No reloading of the game's code** for now (options 7.2 and 7.3)? Recommended: none now; to be studied again when the edits of scenes are built and the build in the background is measured in use.
