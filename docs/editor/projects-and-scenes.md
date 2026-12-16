# Projects and Scenes

A project is a folder with one project file: a file whose name ends in `.vproject`, such as `My Game.vproject`. Its content is TOML. The Assets pane shows its content folder, `Content/` in a project made by the editor. The editor works with one project at a time, or with none.

## The project browser

The editor shows the project browser when it starts, unless the setting `project.auto_load_last_project` of the [preferences file](getting-started.md#settings) opens the last project instead, and on **File > Open Project...**.

| Control | Result |
|---|---|
| A project in the list | Click it and press **Open**, or double-click it |
| **Open Other...** | Choose a folder that contains a project file (`<name>.vproject`) |
| **New Project...** | Shows the New Project dialog |
| **Cancel** or Escape | Closes the browser. The editor runs without a project |

The list holds the projects that were opened before, each with its folder and when it was last opened. Projects whose folder no longer exists are removed from it at startup.

When a project cannot be opened, the browser stays open and says why.

## Creating a project

In the **New Project** dialog, type a name and a location, or choose the location with **Browse...**, and press **Create** or Enter.

The editor creates a folder named after the project inside the location:

```text
<location>/<name>/
├── <name>.vproject
├── Content/
│   └── Scenes/
└── Config/
    └── Rendering.json
```

The project file is named after the project. A character that a file name cannot have (`< > : " / \ | ? *`) is written as `_`. The file keeps its name when the project gets another name later; the editor finds it by its ending. A folder with more than one `.vproject` file is not opened, and the message names the files.

It also creates folders for generated data, such as `.vibe/`. Then it opens the project with a new untitled scene, as [New Scene](#new-scene) makes it.

A project can also have the file `Components.vtypes`, which its game writes: the components that the game describes, which the editor then offers ([Components of the game](entity-operations.md#components-of-the-game)). It is kept with the project, in git.

The dialog stays open and says why when the name is empty, contains `/` or `\`, or is `.` or `..`, when the location is not a folder, or when the project folder already holds a project.

## Project Settings

**Edit > Project Settings...** shows the render settings of the open project. The game and the viewport both draw with them, so what the viewport shows is what the player sees ([ADR-0045](../decisions/ADR-0045-render-settings-of-a-project.md)).

The window opens in the middle of the editor and does not block it: a change shows in the viewport behind it. At its left are a search field and the categories; a click on a category scrolls to its section. The search keeps the settings whose name, description or category has every word typed. The tooltip of a setting's name says what it does.

| Category | Setting | Choices |
|---|---|---|
| Pipeline | Surface | Deferred, Forward, None (2D, with a background colour) |
| Pipeline | Transparent objects | On or off |
| Shadows | Sun shadows, Lamp shadows | Off, Low, Medium, High, Ultra |
| Shadows | Contact shadows | On or off |
| Lighting | Indirect light | Sky only, Probes (light that bounces) |
| Lighting | Ambient occlusion, Reflections | Off, Low, Medium, High, Ultra |
| Lighting | Aerial perspective | On or off |
| Post-processing | Smoothing | Off, Fast (FXAA), Temporal (TAA) |
| Post-processing | Exposure | Fixed (that of the camera), Adapting |
| Post-processing | Bloom | On or off |
| Post-processing | Tone mapping | None, Reinhard, ACES, Filmic, AgX |

A setting whose value differs from that of a new project has a blue dot before its name and a reset button at the end of its row; the Reset button of a section puts all of its settings back.

A change is in the next picture of the viewport and is written at once to `Config/Rendering.json`. A new project starts with shadows of the high tier, probes, ambient occlusion and reflections of the medium tier, contact shadows, bloom and temporal smoothing.

The file can be edited by hand. A setting that it leaves out has the engine's default; a name that is not known makes the file unreadable, and the viewport and the game's log say why. A game reads the file when it starts on the project, and its settings go over those that the game sets in code with `Game::render_pipeline_config`. What the file does not describe, such as a feature that the game adds in code, is not drawn in the viewport.

Without the file the viewport draws with the engine's defaults, as a game that sets nothing draws, and says so in a message at the bottom of the picture; the first change in Project Settings makes the file. Without a project the viewport draws with shadows and nothing else.

## Working without a project

If you cancel the project browser, scenes can still be created, opened and saved anywhere on disk. The Assets pane says "No project is open".

To open a project later, use **File > Open Project...**. Opening or creating a project closes the open scenes; the editor [asks first](#unsaved-changes) about scenes with unsaved changes.

## Scenes

A scene is one JSON file. It holds an id, a name and a list of entities. Each entity has an id, a name, an optional parent, a transform, an enabled flag, tags and components. See also [Scene Format](../scenes/scene-format.md).

Several scenes can be open at once. Each has a tab under the top bar, and its own selection, undo history and unsaved-changes flag.

## New scene

**File > New Scene** or Ctrl+N adds a scene in a new tab. It is called "Untitled Scene", then "Untitled Scene 2" and so on. It starts lit as on a clear day, so that the first object placed in it already looks right:

| Entity | Component | Values |
|---|---|---|
| Sun | `DirectionalLight` | 100,000 lux, colour (1, 0.95, 0.88), 48 degrees above the horizon, casts shadows |
| Sky | `Skybox` | No picture: the sky of a clear day, lit by the sun |
| Camera | `Camera`, `CameraExposure` | The active camera, with the exposure of a sunny day, EV100 15 |

The units are those of [Light Units](../rendering/light-units.md). A scene for other light, such as an interior at night, needs a lower exposure on its camera: a sun of 100,000 lux and EV100 15 belong together.

**File > New Empty Scene** adds a scene without entities. Without a light, the scene is drawn with the engine's fallback light, and without `CameraExposure` the light is shown as it is.

## Opening a scene

| Way | Notes |
|---|---|
| **File > Open Scene...** or Ctrl+O | A file dialog. It starts in the folder of the active scene's file, else in the project's `Content/Scenes` folder. A scene file with another name, such as `old_level.json`, can be opened too, and Save Scene then writes to that same file |
| **File > Open Recent Scene** | The ten scene files opened or saved last |
| Double-click a scene in the Assets pane | |
| Drag a scene from the Assets pane onto the viewport | |

The scene opens in a new tab and becomes the active scene. If the file is already open, the editor switches to its tab. If the file cannot be read as a scene, the Console shows the error.

## Saving

| Action | Result |
|---|---|
| **File > Save Scene** or Ctrl+S | Writes the active scene to its file. A scene with no file gets the Save As dialog |
| **File > Save Scene As...** or Ctrl+Shift+S | A file dialog. The suggested name is `<scene name>.vscene`. A name without that ending gets it: `level` is written as `level.vscene`, and the Console names the file |
| **File > Save Project** | Saves every changed scene that already has a file, then the project file and the asset registry |

Saving sets the scene's name to the file name without `.vscene`. For example, `level1.vscene` gives the name "level1".

Save Project skips scenes with no file. The Console then says how many scenes still need Save As.

A save that fails leaves the scene marked as changed and puts an error in the Console.

## Unsaved changes

A scene that would lose changes if it were closed has a mark after its name on the tab, and the window title shows `*` after the name of the active scene. An untitled scene with no entity, or one still as New Scene made it, is not marked: there is nothing to lose.

The editor asks before it closes such a scene. This happens on **File > Exit**, on the window's close button, when a project is opened or created (the open scenes are closed), and when one scene is closed.

The question names one scene and offers three answers:

| Answer | Result |
|---|---|
| **Save** | Saves the scene named, with the Save As dialog when it has no file. If that dialog is cancelled or the save fails, the question stays and nothing is closed |
| **Don't Save** | Goes on without saving that scene |
| **Cancel** or Escape | Gives up the action. Nothing is closed |

When several scenes have unsaved changes, the question is asked for each in turn, and the action is carried out after the last one.

## Closing a scene

Click the close button on the tab, or use **File > Close Scene** or Ctrl+W for the active scene. A scene with unsaved changes gets the question above.

Closing a scene discards its undo history.

## Autosave

**Edit > Autosave** turns autosave on and off. It is off at first, and the choice is kept.

When it is on, every five minutes at first, the editor writes a copy of each scene that has unsaved changes and a file. The copy goes to a hidden file next to the scene, such as `.level.vscene.autosave`. The scene file itself is not written, so you can still close a scene without its changes.

A copy is removed when its scene is saved or closed. If the editor did not close in order, the copy is still there: when you open the scene again, the editor asks whether to **Recover** the autosaved changes or **Discard** them. Recovered changes are unsaved until you save the scene.

Nothing is autosaved in play mode. A scene that was never saved has no file and gets no copy. **Edit > Autosave Every** sets the interval to 1, 5, 10 or 30 minutes; the choice is kept, and it does not turn autosave on. Another interval can be written as the setting `auto_save_interval_secs` of the [preferences file](getting-started.md#settings), in seconds; the menu then marks no choice.

## Play, Pause and Stop

These buttons in the middle of the [top bar](user-interface.md#top-bar), and their keys F5, F6 and Shift+F5, start and stop the game on the active scene. The game runs as a program of its own, in its own window (ADR-0033); the viewport shows the same scene, without the gizmo and the [markers](user-interface.md#viewport).

| Button | What happens |
|---|---|
| Play | Takes a copy of the active scene, its selection and the camera. Play turns orange and cannot be pressed again, and an orange frame around the viewport says "Playing". When the project names the program of its game, Play writes the scene as it is, saved or not, into `.vibe/Play/` of the project, has Cargo build a package, runs the program to write `Components.vtypes` when the program changed since it last wrote them, and then runs it on that scene |
| Pause | Pause turns orange and the frame says "Paused"; a second click resumes. Disabled while the program of the game runs: it cannot be paused from the editor |
| Stop | Ends the program of the game, puts the copy back and returns to editing: the frame goes away |
| Restart Scene | While the game plays in the Viewport (Ctrl+Shift+F5): the game removes the entities of the scene and spawns the scene again, as it is in the editor with the changes made during Play, in milliseconds and without a new Play. The game keeps what it made itself: its resources and the entities that its code spawned |

While the game plays in the Viewport, a picture, a model, a sky picture or a sound in the project's `Content` folder, a `.vsound` file too, that is saved, by the editor or another program, is read again by the game within about a second, and the game shows the new file. A file that cannot be read keeps what the game showed, and the Console says why. Fonts, sprite sheets, tile maps and the sounds of surfaces (`.vsurface`) reach the game at the next Play.

The project file names the program in its section `[game]`, either a Cargo package or a built program:

```toml
[game]
package = "vibe-demo"        # built with `cargo build --package vibe-demo`, then started
# bin = "vibe-demo"          # the program of the package, when it has several
# manifest = "../Cargo.toml" # when the project is not inside the package's workspace
# program = "Build/MyGame"   # or a built program, against the folder of the project
# arguments = ["--windowed"] # given to the game after the folder of the project
```

For a package, Cargo builds the game once per Play, in its `dev` profile, and the editor starts the program that Cargo says it built; nothing is built when nothing changed. The editor keeps in `.vibe/ComponentTypesProgram.json` which program last wrote `Components.vtypes`, and runs it to write them again only when that program or the file changed.

The game gets the folder of the project as its first argument and runs in that folder. It starts on the scene that the environment variable `VIBE_START_SCENE` names, which a game made with `Game` does by itself. Every line that the program writes is shown in the Console after `game: `, errors and warnings in their colours, and so is its end: a game that fails to build or crashes is reported there, and the editor goes on. When the game ends by itself, play mode ends. Without a `[game]` section Play runs nothing, and says so in the Console.

### While the game is built and started

From the moment Play is pressed until the window of the game shows its first picture, the status bar says what happens:

- the stage: compiling the game, writing the component types, starting the game; for a build also preparing the folder, copying the program, writing the packs and writing the project file;
- a bar with the units of the build that Cargo has done of those that it planned, as Cargo counts them: each library, program and build script that it compiles, and each run of a build script. Until Cargo has counted them the bar moves without an end. A click on it lists the task with what Cargo compiles at that moment;
- the time since Play was pressed, and **Cancel**, which does what Stop does.

The Play button shows a spinner and a bar of the progress under it, and cannot be pressed meanwhile; the frame around the viewport says "Starting the game", then "Playing in the game's window". A game made with `Game` tells the editor when its window shows its first picture (`VIBE_REPORT_SHOWN`, ADR-0042); a toast then says "The game is running" and goes away after a few seconds.

When the build or the game fails, a toast says "Play failed" with the first error and where it is, and stays until it is closed. **Show in Console** brings the Console to the front at that error. The whole output is in the Console, as always; each error or warning of the compiler is one entry there, with its place, its code and its notes under it, and counts once in Error or Warn.

File > Build, Run Build and Update Game Components show their progress in the same way. The Build button of the top bar shows a spinner and a bar while the build runs; a click on it lists the tasks.

### Building in the background

While a project whose game is a Cargo package is open, the editor watches the code of the game: the folder of its package and of each package of the workspace that it depends on, with the workspace's `Cargo.toml`, `Cargo.lock` and `.cargo/config.toml` ([ADR-0114](../decisions/ADR-0114-the-build-in-the-background.md)). A second after you save a change, it builds the game with the same command as Play, at a low priority so that the editor and your other programs stay quick, and then lets the program write `Components.vtypes` when its types changed. Play then finds the game built and starts it at once. Another change while the build runs starts it again; nothing is built while the game runs or while Play or Build builds.

The build shows as **Background Build** in the task list of the status bar, with Cancel. Nothing is said when it goes well. When it fails, one toast says "Background Build failed" with the first error, as Play's does; a new failure takes its place, and a build that goes well closes it. Play pressed while the build runs waits for it and shows its progress, without starting a second Cargo.

**Settings > Build in the Background** turns it off and on; it is on at first, and the choice is kept in the preferences (`play.build_in_background`).

### Shaders while the game plays

A game that Play built in the `dev` profile reads the renderer's shaders from the sources it was built from, `crates/vibe-renderer/src/shaders/` of the engine's workspace, instead of the copies in its program ([ADR-0121](../decisions/ADR-0121-shaders-read-from-the-sources-pass-by-pass.md)). Save a change of a shader while the game plays, and the game draws with it a tenth to a quarter of a second later: it makes again only the passes that read the file, without a build and without starting again. A pass that is made again starts what it keeps over, such as the history of temporal anti-aliasing or the measured exposure.

A shader with a mistake does not stop the game: the Console shows one error with the file, the line, the column and the compiler's message, and the game draws on with the shaders that it had until the file changes again. The build in the background waits while the game runs and builds the changed shaders into the program after Stop. Play gives the game the folder in the variable `VIBE_SHADER_SOURCES`; a game built in `release`, such as the one of File > Build, ignores it and keeps the shaders of its program.

**Update Game Components**, under the list of **Add Component** in the Inspector, runs the program to write `Components.vtypes` again without playing, also when Play would find them up to date, for example after a change of the components of the game, and the list then offers the new types. Stop ends it, for example when a build takes too long.

Stop ends the program and, on Unix, the programs that it started, such as Cargo's compilers. Every game made with `Game` honours `VIBE_START_SCENE`; the programs that a game starts inherit it.

In play mode the scene cannot be changed:

- The Inspector's fields, the gizmos, and Undo, Redo, Paste, Duplicate, Delete and Create Empty are disabled. A change tried in another way is refused, and the Console says why.
- The scene tabs, New Scene, Open Scene, Open Recent Scene and Close Scene are disabled, and a project cannot be opened or created.
- Selecting and moving the camera still work. Stop puts back the selection and the camera of before Play.

After Stop the scene has unsaved changes exactly when it had them before Play, and the undo history is the one of before Play.

## Build and Run

**File > Build** makes the game as players get it, in the folder `Build/` of the project ([ADR-0034](../decisions/ADR-0034-a-build-of-the-project.md)). The build that is there is removed first; the new one is made in `.vibe/Building/` and becomes `Build/` only when it is complete, so a build that fails or is stopped leaves no build:

1. For a package, Cargo builds the program with `cargo build --release`; a built program that the project names is taken as it is. The first build of the demo takes minutes.
2. The program is copied, and the copy writes the packs: `Scenes.vpack` with every scene of the content folders, built with the component types of the game, and `Assets.vpack` with every asset that these scenes name, each with its index.
3. The project file is written, naming the copied program in its section `[game]`, and the configuration folder is copied.

The start scene of the project has to be a scene of its content folders; a build without one fails.

The content folders are not copied: the build reads its scenes and assets from the packs. The editor goes on while the build runs. Every line of Cargo and of the program is shown in the Console, and the end is a message: "Built the project into ..." or "The build failed: ..." with the reason. Stop ends a build that runs. While a build or another program of the game runs, a project cannot be opened or created.

**File > Run Build** starts the program of the build on the folder of the build, as players start it. It does not enter play mode; its lines go to the Console, and Stop ends it. The program of the build can also be started by itself: a game made like the demo finds the project beside its program.

## Scenes in a game

The runtime reads the same JSON format, and what the editor adds to a scene is in the shape that the runtime reads:

| Added in the editor | Components | In a game |
|---|---|---|
| Create > Cube, Plane or Sphere | `Mesh` with that shape, and a `Material` | The shape is drawn |
| Create > Empty Entity | None | Nothing is drawn |
| A dropped model | `Mesh` with the path of the file from the project folder | The model is drawn with the materials of its file, when the game is started on the project or in the project folder |

A game started on the project with `Game::project` runs the scene that the editor opens first, `startup.default_scene` of the project file in the first content folder, and reads the paths of models against the project folder, as the editor does ([A game on a project](../scenes/scene-driven-games.md#a-game-on-a-project)). The demo game in `demo/project/` is such a project.

A scene saved by an earlier version of the editor can have `"Mesh": {"path": ...}` and `"Material": {"color": ...}`. A game does not read these fields: it draws a cube in place of the model, and the material is white. The viewport of the editor shows such a material white as well.

Components that are already in a scene file are kept when the editor saves it, and their values can be changed in the Inspector. A scene built in code or by hand can therefore be opened, rearranged and saved.

## Known limitations

- Untitled scenes are not autosaved.
- The file dialogs list every `.json` file, not only scenes.
- There is no "revert to saved" and no "close all".
