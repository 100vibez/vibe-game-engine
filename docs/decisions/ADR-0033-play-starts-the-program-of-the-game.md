# ADR-0033: The project file names the program of the game, and Play starts it on the open scene

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#611) was merged, which this record named as the maintainer's acceptance. Amended on 2026-12-15 (issue #809): Play builds with `cargo build` and starts the built program, and skips the run of the types when the program did not change; see the amendment below |
| Date | 2026-12-13 |
| Serves | REQ-ASSET-022, REQ-ASSET-023, REQ-EDITOR-078 to REQ-EDITOR-081, REQ-EDITOR-230. Issue #608, line G8 of the plan of the demo game (`devlog/roadmap/demo-game.md`, tracker #558) |

## Context

[ADR-0028](ADR-0028-game-types-in-the-editor.md) decided that play mode starts the program of the game: the editor writes the open scene, saved or not, into a file under `.vibe/`, and starts the game with that file as its first scene; Stop ends the program. The same program, run with `VIBE_WRITE_COMPONENT_TYPES`, writes `Components.vtypes`. It left two questions open: how the editor starts the game, and where the project file names the program.

What exists, checked on `develop` at 9f8bec4:

- The project file (`<name>.vproject`, TOML, `crates/vibe-assets/src/project/descriptor.rs`) has the sections `project`, `engine`, `paths`, `startup`, `targets` and `editor`. None names a program.
- A game finds its project by an argument: the demo takes the folder of the project as its first argument, or else the folder of the project in the repository (ADR-0023). `cargo run -p vibe-demo` runs it; the crate `demo/game` is a member of the workspace, and the project `demo/project` is a folder of the repository beside it.
- `Game::run` writes the component types when `VIBE_WRITE_COMPONENT_TYPES` names a file, and ends without a window. A variable and not an argument, because the arguments belong to the game (ADR-0028).
- The editor's play mode (`crates/vibe-editor/src/session/play.rs`) keeps a copy of the scene, refuses every change until Stop and puts the copy back. It runs nothing: Pause and Resume only change what the toolbar shows.
- The paths in a scene, of assets and of the scenes that instances name, are read against the asset root, which is the folder of the project (REQ-SCENE-011, `SceneSources::files`), not against the folder of the scene file. A scene written to another folder of the project is read the same.

### How shipped engines do it

Three shipped engines were looked at, one of them written in Rust.

All three start the game as a program of its own, give it the project first and the scene to start, and let the project add arguments. Two start a program that they ship, the editor's own program run as the game; the third, like this engine, has a program for each game, and starts it through Cargo, which builds it first when it has changed.

- **Why a program of its own.** Two of the three say it: the editor does not go down when the game crashes.
- **The project and the scene.** One names the project by an argument, and the scene to start by another argument or as a plain argument. One gives the project file and the map as arguments, with a switch for the game. The third passes the path of the scene to the program of the game.
- **More arguments.** One has a setting of the project that adds arguments to the command line of the game when the editor runs it; a placeholder in it lets another program wrap the whole command line. One has a setting for more parameters, which are added to the command line of a game that is started outside the editor.
- **The commands of the third.** Its project is a Cargo workspace with crates for the game, for the editor and for the program of the game on a PC, among others. The editor calls `cargo` commands to build and run the game. The commands are build profiles of the editor's settings; the debug profile builds with `cargo build --package <program>` and runs with `cargo run --package <program>`.

What each of them does, with the sources, is kept outside this repository.

`cargo run` on Unix replaces its own process with the program (checked with Cargo 1.100 on macOS: the program has the process id that the editor started; Cargo's `exec_replace`), so ending that process ends the game. On Windows Cargo starts the program as a child in a job object that ends with Cargo.

## Options considered

### 1. Where the project file names the program

1. **A section `[game]` that names either a Cargo package or a built program.** `package`, with `bin` when the package has several programs and `manifest` when the project is not inside the workspace of the package, is run by `cargo run`; `program` is the path of a built program, against the folder of the project. `arguments` are given to the game in both forms. Cargo builds the game when it has changed; a built program serves a game that is not built by Cargo, or a build that is not the one of the workspace.
2. **A command line.** Anything can be run, but the editor would have to parse or template a line, and the project file would hold a line of the shell that differs between systems.
3. **Only a Cargo package.** Enough for the demo; a game that is built in another way, or a program that a test makes, could not be played.
4. **Only a built program.** The user builds the game before each Play, or the editor builds it with a command that the project file would have to name too.
5. **The `Cargo.toml` of the game names the project**, and the editor finds the package by searching the workspace. The project would not say which program plays it, and the search would read files outside the project.

### 2. How the game is given the scene to start

1. **An environment variable, `VIBE_START_SCENE`**, read by the engine in `Game`, as `VIBE_WRITE_COMPONENT_TYPES` is. Every game made with `Game` opens the scene without code of its own, and the arguments stay the game's.
2. **An argument.** Each game would have to parse it and pass it to the engine; the demo takes its first argument already.
3. **The editor changes the start scene of the project file** for the time of Play. It changes a file in git, and a crash of the editor leaves it changed.

### 3. How the editor starts and watches the program

1. **A child process with its output read on two threads**, one for the standard output and one for the error output, which send each line through a channel. The interface takes the lines and asks whether the process has ended, once a frame, without waiting. Stop ends the process.
2. **The same, read on the interface's thread**, with pipes that do not block. Not portable in the standard library of Rust.
3. **A protocol** between the editor and the game. Needed to see the running game in the editor, not to start and stop it (ADR-0028, not decided there either).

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

- **The command** (changed by the amendment below). For a package: `cargo run --package <package> [--bin <bin>] [--manifest-path <manifest>] -- <project folder> <arguments>`; `cargo` is the program that the variable `CARGO` names, as when the editor itself was started by Cargo, or else `cargo` on the path. For a built program: `<program> <project folder> <arguments>`. The folder of the project is the first argument, as ADR-0023 has a game take it, and the working folder is the folder of the project. The folder, and the files that the variables below name, are made absolute first, because the game runs in another working folder than the editor.
- **The start scene.** `Game` opens the scene file that `VIBE_START_SCENE` names in place of its initial scene, from `Game::project` or `Game::scene` (`vibe_engine::START_SCENE`). The game is the same otherwise: its project, its asset root and its systems. The file is read from the disk when the app is made, also by a game that reads its scenes from a pack, where a path would otherwise be looked up in the pack. Every game made with `Game` honours the variable, in every build, as it does `VIBE_WRITE_COMPONENT_TYPES`: a shipped game is not started with it, and the variable can only open a scene file that the player has. A program that the game starts inherits the variable; a game that starts another game removes it from that program's environment.
- **Play.** The editor writes the active scene, as it is, into `.vibe/Play/<name of its file>`, or `.vibe/Play/Untitled.vscene` for a scene not yet saved, and enters play mode. It runs the program with `VIBE_WRITE_COMPONENT_TYPES` set to `Components.vtypes` of the project, reads the types again when it ends well, and then runs the program with `VIBE_START_SCENE` set to the scene that it wrote at Play, also when the scene was saved under another name in between. A project without the section, or no project, enters play mode as before, with a warning that the game is not run.
- **Stop** ends the program, and play mode as before. A program that ends by itself, well or not, ends play mode too. Pause is not offered while the program runs: the editor cannot pause another program. Stop is enabled whenever a program of the game runs, so that a run that writes the types and does not end, as a long build or a program that ignores the variable, can be cancelled.
- **Ending the programs of the game.** On Unix the program runs in a process group of its own (`CommandExt::process_group(0)`), and Stop sends the group `TERM`, waits at most a quarter of a second for the program, and then sends the group `KILL`, so that Cargo's compilers and build scripts end with Cargo. The signals go through the program `kill`, so that the editor needs no library such as `libc`. On Windows Cargo puts its children in a job object that ends with it. A program that the editor runs is ended when the editor drops it, as when the editor closes.
- **Output.** Each line of the program, from both outputs, is a message of the Console, after `game: `: a line that starts with `error` or has `ERROR` is an error, one that starts with `warning` or has `WARN` is a warning, the others are information, so the errors of Cargo and of the log of the engine show in their colour. The end of the program is a message: information when it ends well or is stopped, an error with its exit status when it does not. A program that cannot be started is an error. None of them ends the editor.
- **Writing the types on request.** File > Write Component Types runs the program with `VIBE_WRITE_COMPONENT_TYPES` while editing, and reads the types again when it ends well. A program that ends well without changing the file, as one that does not run `Game::run`, is a warning, and the types are not read again.
- **The demo** names its program: `[game] package = "vibe-demo"` in `demo/project/Demo.vproject`.

The public names are for the maintainer to choose: `GameConfig` with `cargo`, `built` and `program_in`; `GameProgram`; `GameConfigError`; `ProjectDescriptor::game`; `START_SCENE`; in the editor `GameProcess`, `GameLine`, `EditorSession::write_component_types`, `update_game`, `game_running`, `play_scene_file` and `PLAY_FOLDER`.

### Amendment of 2026-12-15: Cargo builds once, the editor starts the built program, and the types are written when the program changed

Issue #809, step 1 of the study of issue #796. What it changes is the command and when the types are written; the game is still a program of its own that the editor starts (ADR-0028).

**Why.** Measured on the M5 with nothing to build (issue #809, from the study of issue #796): Cargo's check that nothing has to be built costs 0.2 to 0.9 seconds before each `cargo run`, and Play ran two of them; the run that writes the types took 0.67 to 1.33 seconds through `cargo run` and 11 to 31 ms when the built program was started directly. `cargo run` adds nothing that Play needs: the program is the one that `cargo build` makes, and on Unix `cargo run` replaces itself with it.

**The command.** For a package, Play and File > Write Component Types run Cargo once:

```
cargo build --package <package> [--bin <bin>] [--manifest-path <manifest>] --message-format=json-render-diagnostics
```

in the `dev` profile, in the folder of the project, with Cargo's progress line (ADR-0042). Cargo writes its errors as it always does on the error output, and its messages on the standard output, which the Console does not show. The program is the `executable` of a `compiler-artifact` message whose target is of the kind `bin`: the one named `bin`, or else the only one, or else the one with the name of the package, as a build of the project finds it (ADR-0034). The editor then starts it, for the types and for the game, as it starts a built program: `<program> <project folder> <arguments>`, in the folder of the project. A Cargo that fails ends Play with the reason "The game did not compile" and the first error (ADR-0042); the program is not started.

**When the types are written.** Option 1 of question 4 becomes: before a Play whose types are not up to date, and whenever the user asks. After a run that wrote `Components.vtypes`, the editor keeps in `.vibe/ComponentTypesProgram.json` the path of the program, its size and the time of its last change, and the size and the time of `Components.vtypes`. Play skips the run when all of them are as recorded, and the Console says that the types are up to date. File > Write Component Types runs the program in any case.

Other ways that were weighed:

- **A hash of the program** in place of its size and time. A new build always writes the program, which changes its time. The program of the demo in the `dev` profile is 46 MB; SHA-256 of it takes 0.18 s on the M5, at each Play, where the size and the time take a call to the system.
- **Keep `cargo run` for the game and start only the types directly.** It keeps one check of Cargo per Play, and the program would have to be found anyway.
- **ADR-0076**, accepted on 2026-12-15, has the same two steps (its options 4.1 and 4.2); this amendment is that part of it. The rest of ADR-0076 changes how play mode shows the game (in the Viewport) and how the game is started for it.

Consequences of the amendment:

- Play with nothing to build costs one check of Cargo and one start of the game; after a change of the game's code, one build and two starts.
- The game no longer gets the environment that `cargo run` gives a program: `CARGO_MANIFEST_DIR`, `CARGO_PKG_*` and the search path for the dynamic libraries of the build. A game that reads them at run time has to take them at build time (`env!`), as the demo does; a game that links a dynamic library of its build gets it from the system's search path.
- On Windows the game is a child of the editor and not of Cargo; Stop ends it, but not the programs that it started.
- A program that is changed to the same size and time, or types that depend on more than the program, are not seen by Play; File > Write Component Types writes them.

## Consequences

- Play of a project whose game is a Cargo package costs a build when the game has changed, and two starts of the program (since the amendment above: one start when the types are up to date).
- Play writes `Components.vtypes` into the project, a file kept in git. A game that changed its types shows the change in the diff after a Play.
- The editor needs Cargo on the path, or in `CARGO`, to play a game that names a package. A game named by `program` needs none.
- A game that does not take the folder of the project as its first argument gets it anyway. A game made with the demo's rule takes it; another can ignore it.
- Stop ends every program of the group of the game on Unix, also those that the game started and meant to keep. A program that leaves the group, or a program on Windows that is not in Cargo's job object, keeps running after Stop.
- The game is in a process group of its own, so Ctrl+C in the terminal of the editor does not reach it; the editor ends it when it closes, but not when it is killed.
- The lines of the game are only shown; the editor does not read them otherwise. Errors and warnings are told apart by their words, which fits Cargo and the log of the engine and may miss another program's.
- The game shows itself in a window of its own, as ADR-0028 said. The values of the running game are not seen in the editor.

## Not decided here

- A build profile for Play, such as `--release`. The section can gain a field for it.
- Whether the window of the game is shown inside the editor (ADR-0028).
- Several programs for one project, such as one for Android and one for the web.
- Pausing the running game from the editor.
