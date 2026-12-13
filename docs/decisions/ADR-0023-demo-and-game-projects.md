# ADR-0023: The demo lives in `demo/`, and a game opens the project that it is given

| Field | Value |
|---|---|
| Status | Proposed. Merging the pull request that adds this record is the maintainer's acceptance |
| Date | 2026-12-13 |
| Serves | REQ-ASSET-019, REQ-ASSET-020, REQ-ASSET-021. Issue #561, lines G1 and G2 of the plan of the demo game (`devlog/roadmap/demo-game.md`, tracker #558) |

## Context

The demo game is made in the editor and run by the engine. The editor works on a project: a folder with a project file (`<name>.vproject`, [ADR-0017](ADR-0017-file-formats.md)), content folders and a start scene. Until now only the editor read the project file (`crates/vibe-editor/src/project.rs`). A game was given the path of a scene and, if it wanted one, an asset root, and nothing joined the two.

What the editor does with a project, checked on `develop` at 2455b9b:

- It opens the start scene `startup.default_scene` of the project file, read in the first content folder (`ProjectState::default_scene_path`). A new project has the content folder `Content` and a folder `Content/Scenes`, and names no start scene.
- It writes the path of a model into a scene against the folder of the project, such as `Content/Models/robot.glb` (REQ-SCENE-011), and its viewport reads them against that folder (`EditorSession::asset_folder`).
- Opening a project makes the folder `.vibe/` in it, for the asset database, caches and logs.

So two rules exist already: a scene that the project file names is in the first content folder, and the path of an asset is against the folder of the project. A game has to read a project by the same rules, or a scene that works in the editor does not work in the game.

Four questions are decided here: where the demo lives, how a game finds its project, what the engine reads from the project file, and where content that is fetched goes.

### How shipped engines do it

- **Godot.** The project is the folder of `project.godot`; `res://` is that folder, and every path of a resource is written against it ([data paths](https://docs.godotengine.org/en/stable/tutorials/io/data_paths.html)). The scene that a game starts with is the setting `application/run/main_scene`, a `res://` path ([ProjectSettings](https://docs.godotengine.org/en/stable/classes/class_projectsettings.html#class-projectsettings-property-application-run-main-scene)). The program finds the project by the argument `--path`, or else in the working folder; `--upwards` searches the folders above ([command line](https://docs.godotengine.org/en/stable/tutorials/editor/command_line_tutorial.html)). An exported game reads its project from a pack, which `--main-pack` can name.
- **Unreal.** The project is the folder of `<name>.uproject`. The map that a game starts with is `GameDefaultMap` in the section `[/Script/EngineSettings.GameMapsSettings]` of `Config/DefaultEngine.ini`, a path under `/Game/`, which is the folder `Content` of the project; the editor starts with `EditorStartupMap`, another setting ([UGameMapsSettings](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/EngineSettings/UGameMapsSettings), [configuration files](https://dev.epicgames.com/documentation/en-us/unreal-engine/configuration-files-in-unreal-engine)). A game run from the editor's program takes the `.uproject` as its first argument, with `-game` ([command-line arguments](https://dev.epicgames.com/documentation/en-us/unreal-engine/command-line-arguments-in-unreal-engine)). A packaged game finds its content next to its executable.
- **Unity.** The editor opens a project folder named by `-projectPath`, absolute or against the working folder ([editor command line](https://docs.unity.com/en-us/engine/current/manual/unity-editor/command-line-arguments/editor)). A built player starts with the first scene of the scene list of the build ([scene list](https://docs.unity.com/en-us/engine/current/manual/building-and-publishing/build-settings/build-profile-scene-list)), and reads its data from the folder `<executable>_Data` next to the executable, or from `Contents` in the app bundle on macOS ([Application.dataPath](https://docs.unity.com/en-us/engine/current/script-reference/unityengine/application/datapath)).

All three keep the start scene in a file of the project, written by the editor. All three name the project by an argument while it is being made, and find their data next to the executable once it is built.

## Options considered

### 1. Where the demo lives

1. **`demo/`, with the project in `demo/project/` and the crate in `demo/game/`.** The project is a folder that the editor opens, with nothing in it but the project. The crate can be started on another project.
2. **Under `examples/`, as `examples/demo-game/`.** It is found next to the other programs. But an example in this repository is a small program that shows one feature, run from the root of the repository; the demo is a game with a project, content that is fetched, many scenes and tests of its own. It would be the only example with a project.
3. **The crate inside the project, in its folder `Source/`.** That is how Unreal does it, and the project file has `source_root = "Source"` already. The folder that the editor opens then holds a `Cargo.toml` and code, and the crate is tied to that one project.
4. **A repository of its own.** The demo would build against a released engine. There is none, and every gap that the demo finds would need two pull requests.

### 2. How a game finds its project

1. **The game names the folder** when it starts the engine. The engine searches nowhere by itself.
2. **The engine searches the working folder and the folders above** for a project file, as `ProjectDescriptor::find_in_directory` can. A game started from another folder finds another project or none.
3. **The folder of the executable.** Right for a built game, as Unity and Unreal do; wrong for `cargo run`, whose executable is in `target/`.
4. **An environment variable.** Easy to forget, and the same in every program of a shell.

For the demo, which folder it names: the first argument, as Unreal and Godot take it, or else the folder of the project in this repository, which the build knows (`CARGO_MANIFEST_DIR`). Or the working folder, which works only when the demo is started from `demo/project`.

### 3. What the engine reads from the project file

1. **The name, the start scene and the content folders**, by the editor's rules: the start scene in the first content folder, the paths of assets against the folder of the project.
2. **One root for everything**, as Godot's `res://`: the start scene against the folder of the project too. The start scene of a project would then be `Content/Scenes/Main.vscene`. The editor, the projects that exist and the meaning of `startup.default_scene` change.
3. **The content folder as the root of assets too**, as Unreal's `/Game/`. REQ-SCENE-011 decided against it: a project can have several content folders, and the path would not say which one.
4. **Everything in the file**, also the targets, the version of the engine and `default_game_mode`. Nothing uses them yet, and each needs a rule of its own.

### 4. Where content that is fetched goes

1. **`Content/Fetched/` in the project, not kept in git.** The editor's Assets pane sees it, and a scene names a file as `Content/Fetched/...`, like any other.
2. **A second content folder of the project, `Fetched/`.** Its files are not under `Content`, and a scene would name them as `Fetched/...`; the start scene and the other scenes stay in the first content folder.
3. **Outside the project**, in `external/` like Sponza (`scripts/fetch_sponza.py`). The editor does not see it, and the paths in the scenes would leave the project.

## Decision

Option 1 for the place, option 1 for how a game finds its project, with the first argument or the folder of the repository for the demo, option 1 for what is read, and option 1 for content that is fetched.

- **`demo/project/`** is the project: `Demo.vproject`, written as the editor writes a new project, with `startup.default_scene = "Scenes/Grey.vscene"`, the scene `Content/Scenes/Grey.vscene` made only of primitives, and a `.gitignore` for `.vibe/` and `Content/Fetched/`.
- **`demo/game/`** is the crate `vibe-demo`, a member of the workspace. `cargo run -p vibe-demo` runs the project of the repository; `cargo run -p vibe-demo -- <folder>` runs another.
- **`Project::open(path)`** in `vibe-assets` reads a project from its folder or from its project file. It writes nothing, and makes the folder absolute (REQ-ASSET-019).
- **`start_scene_file`** is the one rule for the start scene, `startup.default_scene` in the first content folder. The editor's `ProjectState::default_scene_path` and `Project::start_scene` both call it (REQ-ASSET-020). `Project::scene_file` names another scene of the project by the same rule.
- **`Game::project(project)`** in `vibe-engine` makes the start scene the initial scene, the folder of the project the asset root, and the name of the project the title of the window, and puts the project into the world as a resource (REQ-ASSET-021).
- The engine reads no other part of the project file.

The public names are for the maintainer to choose: `Project` with `open`, `name`, `root`, `file`, `descriptor`, `paths`, `asset_root`, `scene_file` and `start_scene`; `start_scene_file`; `ResolvedPaths::content_file`; `Game::project`.

## Consequences

- There are still two roots: the path of a scene that the project file names is in the first content folder, the path of an asset is against the folder of the project. They are now written in one place each, and the editor and the game use the same code. A game that changes to a scene of the project names it with `Project::scene_file`.
- A game that is not started on a project works as before: `Game::scene` takes a path against the working folder, and the asset root is what the game gives.
- The demo's executable has the folder of the repository in it. Moved to another machine, it needs the folder as an argument. A built game is G9 of the plan of the demo, and decides then whether it reads its project next to the executable.
- The project file says `source_root = "Source"`, which is not where the code of the demo is. The engine does not read it.
- The editor makes `.vibe/` in a project that it opens. The test that opens the demo in the editor works on a copy of the project, so the repository gets no `.vibe/` from the tests.
- A scene of the project in a pack of scenes is named by its path in the file system, which is absolute. A pack built for the project needs names that do not depend on where the project is. That belongs to G9.
- `demo/` is one more folder at the root of the repository. The check of the ECS border (`scripts/code_standards.py`) looks only in `crates/` and `examples/`; the length of files and functions and the use of `.unwrap()` are checked for the demo too, because they come from clippy and from every `.rs` file.

## Not decided here

- How a built game finds its project and its packs (G9).
- How the editor learns the components of the demo (G7), and whether play mode runs the game (G8).
- The content and the script that fetches it (G14). This record only says where it goes.
- Whether the engine checks `engine.min_version` of a project.
