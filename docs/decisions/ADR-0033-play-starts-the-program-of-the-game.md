# ADR-0033: The project file names the program of the game, and Play starts it on the open scene

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-ASSET-022, REQ-ASSET-023, REQ-EDITOR-078 to REQ-EDITOR-081. Issue #608, line G8 of the plan of the demo game (`devlog/roadmap/demo-game.md`, tracker #558) |

## Context

[ADR-0028](ADR-0028-game-types-in-the-editor.md) decided that play mode starts the program of the game: the editor writes the open scene, saved or not, into a file under `.vibe/`, and starts the game with that file as its first scene; Stop ends the program. The same program, run with `VIBE_WRITE_COMPONENT_TYPES`, writes `Components.vtypes`. It left two questions open: how the editor starts the game, and where the project file names the program.

What exists, checked on `develop` at 9f8bec4:

- The project file (`<name>.vproject`, TOML, `crates/vibe-assets/src/project/descriptor.rs`) has the sections `project`, `engine`, `paths`, `startup`, `targets` and `editor`. None names a program.
- A game finds its project by an argument: the demo takes the folder of the project as its first argument, or else the folder of the project in the repository (ADR-0023). `cargo run -p vibe-demo` runs it; the crate `demo/game` is a member of the workspace, and the project `demo/project` is a folder of the repository beside it.
- `Game::run` writes the component types when `VIBE_WRITE_COMPONENT_TYPES` names a file, and ends without a window. A variable and not an argument, because the arguments belong to the game (ADR-0028).
- The editor's play mode (`crates/vibe-editor/src/session/play.rs`) keeps a copy of the scene, refuses every change until Stop and puts the copy back. It runs nothing: Pause and Resume only change what the toolbar shows.
- The paths in a scene, of assets and of the scenes that instances name, are read against the asset root, which is the folder of the project (REQ-SCENE-011, `SceneSources::files`), not against the folder of the scene file. A scene written to another folder of the project is read the same.

### How shipped engines do it

- **Godot.** The editor runs the project in a separate process of the same Godot program, so that a game that crashes does not take the editor down ([game embedding](https://docs.godotengine.org/en/stable/tutorials/editor/game_embedding.html)). The program is given the project by `--path` and the scene to start by `--scene` or as a plain argument ([command line](https://docs.godotengine.org/en/stable/tutorials/editor/command_line_tutorial.html)). The start scene of a game is the setting `application/run/main_scene`; the setting `editor/run/main_run_args` adds arguments to the command line of the game when the editor runs it, and its placeholder `%command%` lets another program wrap Godot's own command line, as in `prime-run %command%` ([ProjectSettings](https://docs.godotengine.org/en/stable/classes/class_projectsettings.html)).
- **Fyrox**, in Rust. A project made by `fyrox-template` is a Cargo workspace with the crates `game`, `editor` and `executor`, among others; the executor is the program of the game on a PC ([scripting](https://fyrox-book.github.io/beginning/scripting.html)). "The editor calls `cargo` commands to build and run your game in a separate process", so that it does not crash when the game does ([editor overview](https://fyrox-book.github.io/beginning/editor_overview.html)). The commands are build profiles of the editor's settings; the profile Debug builds with `cargo build --package executor` and runs `cargo run --package executor` ([fyrox-build-tools](https://docs.rs/crate/fyrox-build-tools/1.0.1/source/src/lib.rs), [build settings](https://docs.rs/crate/fyroxed_base/1.0.0/source/src/settings/build.rs)). In play mode the editor passes the path of the scene to the executor ([executor](https://fyrox-book.github.io/scripting/executor.html)).
- **Unreal.** Standalone Game "launches the game in a standalone version outside of the Editor" ([playing in the editor](https://dev.epicgames.com/documentation/en-us/unreal-engine/playing-and-simulating-in-unreal-engine)). The program is the editor's own executable in game mode, given the project file and the map: `UnrealEditor.exe MyGame.uproject /Game/Maps/BonusMaps/BonusMap.umap -game` ([command-line arguments](https://dev.epicgames.com/documentation/unreal-engine/command-line-arguments-in-unreal-engine), [running Unreal Engine](https://dev.epicgames.com/documentation/en-us/unreal-engine/running-unreal-engine)). The Play In Editor settings have "Additional Launch Parameters", which are "included as part of the command line for standalone games" ([Play In Editor settings](https://dev.epicgames.com/documentation/en-us/unreal-engine/play-in-editor-settings-in-unreal-engine)).

All three start the game as a program of its own, give it the project first and the scene to start, and let the project add arguments. Godot and Unreal start a program that they ship; Fyrox, like this engine, has a program for each game, and starts it through Cargo, which builds it first when it has changed.

`cargo run` on Unix replaces its own process with the program (checked with Cargo 1.100 on macOS: the program has the process id that the editor started; Cargo's `exec_replace`), so ending that process ends the game. On Windows Cargo starts the program as a child in a job object that ends with Cargo.

## Options considered

### 1. Where the project file names the program

1. **A section `[game]` that names either a Cargo package or a built program.** `package`, with `bin` when the package has several programs and `manifest` when the project is not inside the workspace of the package, is run by `cargo run`; `program` is the path of a built program, against the folder of the project. `arguments` are given to the game in both forms. Cargo builds the game when it has changed, as Fyrox does; a built program serves a game that is not built by Cargo, or a build that is not the one of the workspace.
2. **A command line**, as Godot's `main_run_args` with `%command%` and Fyrox's build profiles. Anything can be run, but the editor would have to parse or template a line, and the project file would hold a line of the shell that differs between systems.
3. **Only a Cargo package.** Enough for the demo; a game that is built in another way, or a program that a test makes, could not be played.
4. **Only a built program.** The user builds the game before each Play, or the editor builds it with a command that the project file would have to name too.
5. **The `Cargo.toml` of the game names the project**, and the editor finds the package by searching the workspace. The project would not say which program plays it, and the search would read files outside the project.

### 2. How the game is given the scene to start

1. **An environment variable, `VIBE_START_SCENE`**, read by the engine in `Game`, as `VIBE_WRITE_COMPONENT_TYPES` is. Every game made with `Game` opens the scene without code of its own, and the arguments stay the game's.
2. **An argument**, as Godot's `--scene` and the map of Unreal. Each game would have to parse it and pass it to the engine; the demo takes its first argument already.
3. **The editor changes the start scene of the project file** for the time of Play. It changes a file in git, and a crash of the editor leaves it changed.

### 3. How the editor starts and watches the program

1. **A child process with its output read on two threads**, one for the standard output and one for the error output, which send each line through a channel. The interface takes the lines and asks whether the process has ended, once a frame, without waiting. Stop ends the process.
2. **The same, read on the interface's thread**, with pipes that do not block. Not portable in the standard library of Rust.
3. **A protocol** between the editor and the game, as Godot's remote debugger. Needed to see the running game in the editor, not to start and stop it (ADR-0028, not decided there either).

### 4. When the component types are written

1. **Before each Play, and when the user asks.** The program is run first with `VIBE_WRITE_COMPONENT_TYPES` and ends at once; Cargo builds it in that run, so the run of the game that follows starts without a build. The Inspector then knows every type of the game that is played. It costs one more start of the program at each Play.
2. **Only when the user asks.** Play is faster by one start, and the file can be out of date while the game runs with newer types.

## Decision

Option 1 for the section, option 1 for the scene, option 1 for the process, and option 1 for the types.

- **The section `[game]`** of the project file names the program of the game. It has either `package` (with `bin` and `manifest` when they are needed) or `program`, and `arguments`. A project file without the section is read as before, and written without it. `vibe_assets::project::GameConfig` is the section, and `GameConfig::program_in(root)` gives a `GameProgram`: `Cargo` or `Built`, or an error that says that the section names both or neither.

  ```toml
  [game]
  package = "vibe-demo"
  ```

- **The command.** For a package: `cargo run --package <package> [--bin <bin>] [--manifest-path <manifest>] -- <project folder> <arguments>`; `cargo` is the program that the variable `CARGO` names, as when the editor itself was started by Cargo, or else `cargo` on the path. For a built program: `<program> <project folder> <arguments>`. The folder of the project is the first argument, as ADR-0023 has a game take it, and the working folder is the folder of the project. The folder, and the files that the variables below name, are made absolute first, because the game runs in another working folder than the editor.
- **The start scene.** `Game` opens the scene file that `VIBE_START_SCENE` names in place of its initial scene, from `Game::project` or `Game::scene` (`vibe_engine::START_SCENE`). The game is the same otherwise: its project, its asset root and its systems. The file is read from the disk when the app is made, also by a game that reads its scenes from a pack, where a path would otherwise be looked up in the pack. Every game made with `Game` honours the variable, in every build, as it does `VIBE_WRITE_COMPONENT_TYPES`: a shipped game is not started with it, and the variable can only open a scene file that the player has. A program that the game starts inherits the variable; a game that starts another game removes it from that program's environment.
- **Play.** The editor writes the active scene, as it is, into `.vibe/Play/<name of its file>`, or `.vibe/Play/Untitled.vscene` for a scene not yet saved, and enters play mode. It runs the program with `VIBE_WRITE_COMPONENT_TYPES` set to `Components.vtypes` of the project, reads the types again when it ends well, and then runs the program with `VIBE_START_SCENE` set to the scene that it wrote at Play, also when the scene was saved under another name in between. A project without the section, or no project, enters play mode as before, with a warning that the game is not run.
- **Stop** ends the program, and play mode as before. A program that ends by itself, well or not, ends play mode too. Pause is not offered while the program runs: the editor cannot pause another program. Stop is enabled whenever a program of the game runs, so that a run that writes the types and does not end, as a long build or a program that ignores the variable, can be cancelled.
- **Ending the programs of the game.** On Unix the program runs in a process group of its own (`CommandExt::process_group(0)`), and Stop sends the group `TERM`, waits at most a quarter of a second for the program, and then sends the group `KILL`, so that Cargo's compilers and build scripts end with Cargo. The signals go through the program `kill`, so that the editor needs no library such as `libc`. On Windows Cargo puts its children in a job object that ends with it. A program that the editor runs is ended when the editor drops it, as when the editor closes.
- **Output.** Each line of the program, from both outputs, is a message of the Console, after `game: `: a line that starts with `error` or has `ERROR` is an error, one that starts with `warning` or has `WARN` is a warning, the others are information, so the errors of Cargo and of the log of the engine show in their colour. The end of the program is a message: information when it ends well or is stopped, an error with its exit status when it does not. A program that cannot be started is an error. None of them ends the editor.
- **Writing the types on request.** File > Write Component Types runs the program with `VIBE_WRITE_COMPONENT_TYPES` while editing, and reads the types again when it ends well. A program that ends well without changing the file, as one that does not run `Game::run`, is a warning, and the types are not read again.
- **The demo** names its program: `[game] package = "vibe-demo"` in `demo/project/Demo.vproject`.

The public names are for the maintainer to choose: `GameConfig` with `cargo`, `built` and `program_in`; `GameProgram`; `GameConfigError`; `ProjectDescriptor::game`; `START_SCENE`; in the editor `GameProcess`, `GameLine`, `EditorSession::write_component_types`, `update_game`, `game_running`, `play_scene_file` and `PLAY_FOLDER`.

## Consequences

- Play of a project whose game is a Cargo package costs a build when the game has changed, and two starts of the program.
- Play writes `Components.vtypes` into the project, a file kept in git. A game that changed its types shows the change in the diff after a Play.
- The editor needs Cargo on the path, or in `CARGO`, to play a game that names a package. A game named by `program` needs none.
- A game that does not take the folder of the project as its first argument gets it anyway. A game made with the demo's rule takes it; another can ignore it.
- Stop ends every program of the group of the game on Unix, also those that the game started and meant to keep. A program that leaves the group, or a program on Windows that is not in Cargo's job object, keeps running after Stop.
- The game is in a process group of its own, so Ctrl+C in the terminal of the editor does not reach it; the editor ends it when it closes, but not when it is killed.
- The lines of the game are only shown; the editor does not read them otherwise. Errors and warnings are told apart by their words, which fits Cargo and the log of the engine and may miss another program's.
- The game shows itself in a window of its own, as ADR-0028 said. The values of the running game are not seen in the editor.

## Not decided here

- A build profile for Play, such as `--release`, as the profiles of Fyrox. The section can gain a field for it.
- Whether the window of the game is shown inside the editor, as Godot 4.4 does (ADR-0028).
- Several programs for one project, as Fyrox's executors for Android and the web.
- Pausing the running game from the editor.
