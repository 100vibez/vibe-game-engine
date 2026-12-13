# ADR-0034: A build is a folder with the program, the packs and the project file, and the program writes the packs

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-ASSET-024 to REQ-ASSET-026, REQ-EDITOR-082, REQ-EDITOR-083. Issue #623, line G9 of the plan of the demo game (`devlog/roadmap/demo-game.md`, tracker #558) |

## Context

Line G9 of the plan asks for a build made in the editor: the scenes and assets of the project in packs, and a run of the game from them. It ends milestone M2: the courtyard runs the same from the editor and from the build.

What exists, checked on `develop` at e2e92d7:

- `build_scene_pack_files` (`crates/vibe-engine/src/scene_pack.rs`) builds runtime scenes with a `ComponentRegistry` and writes them into a pack, with a stamp of the component types; `ScenePack` refuses a pack that was built for other types (REQ-SCENE-029). Its documentation says that a game with types of its own calls it with its own registry.
- `assets_of_scenes` (`crates/vibe-engine/src/scene_assets.rs`) lists the assets that scenes name, and `SceneAssets::build_pack_files` writes them into a pack (REQ-ASSET-012).
- `Game::scene_pack` and `Game::asset_pack` make a game read from packs. A scene with a path is looked up in the pack by that path as it is (`Scenes::read`); an asset is looked up by its path against the asset root (`AssetReader::of_pack_files`).
- A game on a project (`Game::project`, ADR-0023) names its start scene by an absolute path, the first content folder joined to `startup.default_scene`, and the demo names the next level the same way (`Project::scene_file`). ADR-0023 noted that a pack built for the project needs names that do not depend on where the project is.
- The editor does not link the code of the game (ADR-0028). It starts the program that the section `[game]` names, with `cargo run` for a package (ADR-0033), and the program writes the component types when `VIBE_WRITE_COMPONENT_TYPES` asks for them.
- The demo finds its project by its first argument, or else in the repository (ADR-0023), which a program moved to another machine does not have.

### How shipped engines do it

- **Godot.** Export Project makes "a playable build (Godot executable and project data)" for a preset; Export PCK/ZIP only the data. An export preset chooses the resources: all of them, selected scenes and resources, or all but some; files and folders whose names begin with a dot are never exported ([exporting projects](https://docs.godotengine.org/en/stable/tutorials/export/exporting_projects.html)). For Windows "the exporter takes all the project files and creates a `data.pck` file", which can also be embedded in the executable ([exporting for Windows](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_windows.html)). The program is a template that Godot ships; only the data is built.
- **Unity.** A build profile has a scene list: "Unity builds scenes in the order they appear in the list", and scenes can be excluded ([scene list](https://docs.unity.com/en-us/engine/current/manual/building-and-publishing/build-settings/build-profile-scene-list)). Build "build[s] the Player without launching it"; Build and Run builds it "and open[s] it on your target platform"; a Build Path makes builds "save to the specified path without prompting" ([build profiles reference](https://docs.unity.com/en-us/engine/current/manual/building-and-publishing/build-settings/build-profiles-reference)). The player reads its data from `<executable>_Data` beside the executable (ADR-0023).
- **Fyrox**, in Rust, as this engine. A build for a PC is `cargo build --package executor --release`; the executable is copied into a new folder, and the folders of assets beside it, which "clones all the assets, even those that aren't actually used" ([shipping for PC](https://fyrox-book.github.io/shipping/pc.html)). The editor's File > Export Project does the same in a few clicks ([shipping](https://fyrox-book.github.io/shipping/shipping.html)).

All three put the program and its data into one folder, and the program finds its data beside itself. Godot and Unity offer Build and Run. Godot and Unity build data that the editor understands; Fyrox, whose editor does not run the code of the game either, copies the source files of assets, and its game reads them as in the editor.

## Options considered

### 1. Who writes the packs

1. **The program of the game**, run with `VIBE_BUILD_PACKS` set to the folder, as it writes the component types with `VIBE_WRITE_COMPONENT_TYPES`. It builds the scenes with its own registry, so the stamp is the one that the game checks.
2. **The editor.** It has the types of the engine and the description of the types of the game (`Components.vtypes`), but not their Rust types: a component of the game would be carried as text, and the stamp would be the editor's.
3. **A program of the engine** (`vibe-scene-pack`), as today for scenes without types of a game. The same problem as 2.

### 2. What the packs hold

1. **Every scene of the content folders of the project, and every asset that they name.** Nothing to keep up to date. A scene that the game never opens is built too.
2. **A list of scenes in the project file**, as Unity's scene list and Godot's selected scenes. The list has to be kept, and a level that the game opens by name and that is not listed fails only in the build.
3. **The start scene and the scenes that the scenes name.** A level that the game changes to is named by a component of the game (the demo's `LevelExit`), which the build cannot read without the types.

### 3. The names in the pack of scenes

1. **The path against the folder of the project**, `Content/Scenes/Courtyard.vscene`, as an asset is named. A game that names a scene by a path in the folder of its asset root finds it by its path against that root. A game that names it by a relative path finds it as before.
2. **The path in the first content folder**, `Scenes/Courtyard.vscene`, as the project file names it. Scenes of other content folders would have no name, and instances name scenes against the folder of the project.
3. **The absolute path**, as today. A build would only run in the folder where it was made.

### 4. The program

1. **For a package, `cargo build --release --package <package>`, with `--bin` and `--manifest-path` as for Play, and the program copied into the folder; a built program is copied.** Cargo is asked for `--message-format=json-render-diagnostics`: its errors are written as always, and its messages say which program it built, also with another target folder or a target triple.
2. **The path of the program in `target/release`**, found by `cargo metadata`. Wrong with `--target` or a build target in Cargo's configuration.
3. **The build of Play** (`cargo run`, a debug build). Slower games, and a program that is not the one that players get.

### 5. The folder and how the game finds its packs

1. **`Build/` in the folder of the project**, with the program, the four files `Scenes.vpack`, `Scenes.vidx`, `Assets.vpack`, `Assets.vidx`, the project file and the configuration folder. The build is a project: `Project::open` reads it, and a project whose folder has the four packs is read from them (`Game::project`). The project file of the build names the program in its section `[game]`, so the build can be run as a project. A game started without an argument finds the project beside its program.
2. **`.vibe/Built/`**, where the project keeps generated files. Hidden, and removed with the caches.
3. **A folder that the user chooses each time**, as Godot and Unity ask. A dialog on every build; a setting for it can come later.
4. **A section of the project file that names the packs.** One more thing to write; the files beside the project file say it already.

## Decision

Option 1 for who writes the packs, option 1 for what they hold, option 1 for the names, option 1 for the program, and option 1 for the folder.

- **The folder of the build** is `Build/` in the folder of the project. It holds:
  - the program of the game;
  - `Scenes.vpack` and `Scenes.vidx`, every scene of the content folders of the project (`Project::scenes`: files ending in `.vscene`, without files and folders whose names begin with a dot), built with the component types of the game, each under its path against the folder of the project;
  - `Assets.vpack` and `Assets.vidx`, every asset that these scenes name (`assets_of_scenes`), with the settings beside an asset that the engine reads;
  - the project file, with the section `[game]` naming the program of the build (`program = "<file>"`) and the arguments of the project;
  - the configuration folder of the project, when it exists, at the place that `paths.config_root` names when that is a folder inside the project (`Config/` by default), or else at `Config/`, which the project file of the build then names.
  No content folder is copied: the game of the build reads every scene and asset from the packs.
- **Build** (File > Build in the editor) is a row of steps:
  1. The build that is in `Build/` is removed, and an empty folder `.vibe/Building/` is made. The build is made there, and takes the place of `Build/` only when it is complete, so `Build/` is a whole build or not there: a build that fails or is stopped leaves no build, and Run Build refuses until the next build is done.
  2. For a package, `cargo build --release --package <package>` with `--bin` and `--manifest-path` when the project names them, in the folder of the project; the program is taken from Cargo's messages: the one named by `bin`, or else the only one, or else the one with the name of the package. A project that names a built program has it copied instead; a built program inside `Build/` or `.vibe/Building/` is refused, because the build removes those folders.
  3. The program is copied into `.vibe/Building/`.
  4. The copy is run on the folder of the project with `VIBE_BUILD_PACKS` set to `.vibe/Building/`.
  5. The packs are checked, the project file and the configuration are written, and `.vibe/Building/` is renamed to `Build/`.

  The editor never waits: each program is a `GameProcess`, as for Play, and the work on files of steps 1, 3 and 5 runs on a thread of its own; `update_game` goes on with the next step. The lines of the programs go to the Console, Stop ends the step that runs (it waits for work on files, which is short) and removes `.vibe/Building/`, and each failure is an error of the Console that begins with "The build failed", after which the editor goes on. What the build works on (the folder and the file of the project, its configuration and its section `[game]`) is read when it starts. A project cannot be opened or created while a program of the game runs, as in play mode.
- **The program writes the packs.** `Game::run` with `VIBE_BUILD_PACKS` (`vibe_engine::BUILD_PACKS`) calls `Game::build_packs` and returns without a window; a build that fails writes `error: ...` and ends the process with the exit code 1. The packs are not written when the content folders have no scene, when the project names no start scene, or when the start scene is not among the scenes of the content folders (a file that is missing, outside them, or named in another case), because the build would not start. A game on a build, whose project has the four packs, leaves the variable alone: it writes a warning and runs, so that a player who has the variable set gets the game, and a build is never written over by itself. It keeps the runtime scenes in `.vibe/Built/Scenes` of the project, so that the next build builds again only the scenes that changed (REQ-SCENE-030).
- **The game of the build.** `Game::project` on a folder whose project has the four packs (`Project::packs`) reads its scenes and its assets from them. A scene that the game names by a path in the folder of its asset root is looked up in the pack by its path against that root; so the start scene of the project and `Project::scene_file` work unchanged. This mapping is in `Scenes::read` only: an open world (`Worlds`, `PackedScenes::world` and `cell`) is still looked up by the path as it is given, so a world named by an absolute path is not found in the pack of a build.
- **Run** (File > Run Build) starts the program that the project file of the build names, on the folder of the build, as Play starts a built program; it does not enter play mode, and Stop ends it.
- **The demo** takes its first argument, or else the folder of its program when it has a project file (`project_beside_program`), or else the folder in the repository. `Build/` is in the `.gitignore` of `demo/project`.

The public names are for the maintainer to choose: `ProjectPacks`, `Project::packs`, `Project::scenes`, `project_beside`, `project_beside_program`, `SCENE_PACK_FILE` and the three other names of files; `BUILD_PACKS`, `Game::build_packs`, `ProjectPacksReport`, `BuildPacksError`; in the editor `project_build` with `BUILD_FOLDER`, `build_folder`, `cargo_build_command`, `built_program`, `program_of`, `copy_program`, `write_build_project`, and `EditorSession::build_project`, `run_build`, `build_folder`, `has_build`.

## Consequences

- A build needs Cargo for a game that is a package, as Play does, and takes minutes the first time: the release build of the game and of the engine. The packs are built by the release program, so a build costs one more start of the program.
- Every scene of the content folders goes into the pack, also one that the game does not use, and a scene that cannot be built stops the build. An asset that only the code of the game names, or a component type of the game, is not in the pack of assets, and fails in the build.
- The game of the build reads no file of the content folders: a game that opens a file of its project itself, beside the engine, does not find it, unless it is in the configuration folder.
- A scene named by a path in the folder of the asset root is now looked up in a pack by its path against that root, also in a game that is not a build. A pack whose scenes are named by absolute paths in that folder is not found any more; the packs that the engine writes are named by relative paths.
- The build is made for the machine of the editor: its system and processor. The program is copied as it is, without an icon, a bundle or a signature.
- The folder of the build is in the project. A project made in the editor gets no `.gitignore` for it; the demo has one.

## Not decided here

- Open worlds in a build: `ScenePackSettings::worlds` is not set, so a world is in the pack as one scene. Which scenes are worlds is said by the code of the game today. The mapping of a path in the asset root to its name in the pack is in `Scenes::read`; whoever builds worlds into the pack of a build moves it into the pack (`PackedScenes`), so that scenes, worlds and cells are found by the same rule.
- A list of scenes, or of assets that only the code names, in the project file.
- Builds for other systems, a debug build, and a folder chosen by the user.
- Build and Run as one action, as Unity has.
