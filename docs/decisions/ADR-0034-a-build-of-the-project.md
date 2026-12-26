# ADR-0034: A build is a folder with the program, the packs and the project file, and the program writes the packs

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-13: the pull request that added this record (#635) was merged, which this record named as the maintainer's acceptance. Amended on 2026-12-25 (issues #1298 and #1366): the game names the assets that only its code names, and a build checks everything before it writes its packs. Amended on 2026-12-26 (issue #1370): a file that scenes name in two ways is in the pack once, under both names; see the two amendments below. The amendment of 2026-12-26 on declared fields (issue #1473) is proposed; merging its pull request accepts it |
| Date | 2026-12-13 |
| Serves | REQ-ASSET-024 to REQ-ASSET-026, REQ-EDITOR-082, REQ-EDITOR-083. Issue #623, line G9 of the plan of the demo game (`devlog/roadmap/demo-game.md`, tracker #558). The amendment of 2026-12-25 serves REQ-ASSET-012 (criteria 2 and 4) and REQ-ASSET-024 (criteria 4 and 7). The amendment of 2026-12-26 serves REQ-ASSET-012 (criteria 3 to 6) and REQ-ASSET-013 |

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

Three shipped engines were looked at, one of them written in Rust, as this engine.

All three put the program and its data into one folder, and the program finds its data beside itself. Two of them offer Build and Run. The same two build data that the editor understands; the third, whose editor does not run the code of the game either, copies the source files of assets, and its game reads them as in the editor.

- **What goes into a build.** One chooses the resources by a preset: all of them, selected scenes and resources, or all but some; files and folders whose names begin with a dot are never exported. One has a list of scenes, which are built in the order of the list and can be left out of it. The third copies the folders of assets whole, also the assets that are not used.
- **The data.** One writes all the files of the project into one pack file, which can also be put inside the executable; it can also export the data alone. One reads its data from a folder beside the executable (ADR-0023).
- **The program.** One ships it as a template; only the data is built. The third builds it with `cargo build --package <program> --release` and copies the executable into a new folder, with the folders of assets beside it; its editor does the same from a menu.
- **Build, run and the folder.** One has a Build that makes the game without starting it, and a Build and Run that makes it and opens it on the target platform; a path that is set for builds saves them there without asking.

What each of them does, with the sources, is kept outside this repository.

## Options considered

### 1. Who writes the packs

1. **The program of the game**, run with `VIBE_BUILD_PACKS` set to the folder, as it writes the component types with `VIBE_WRITE_COMPONENT_TYPES`. It builds the scenes with its own registry, so the stamp is the one that the game checks.
2. **The editor.** It has the types of the engine and the description of the types of the game (`Components.vtypes`), but not their Rust types: a component of the game would be carried as text, and the stamp would be the editor's.
3. **A program of the engine** (`vibe-scene-pack`), as today for scenes without types of a game. The same problem as 2.

### 2. What the packs hold

1. **Every scene of the content folders of the project, and every asset that they name.** Nothing to keep up to date. A scene that the game never opens is built too.
2. **A list of scenes in the project file.** The list has to be kept, and a level that the game opens by name and that is not listed fails only in the build.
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
3. **A folder that the user chooses each time.** A dialog on every build; a setting for it can come later.
4. **A section of the project file that names the packs.** One more thing to write; the files beside the project file say it already.

## Decision

Option 1 for who writes the packs, option 1 for what they hold, option 1 for the names, option 1 for the program, and option 1 for the folder.

- **The folder of the build** is `Build/` in the folder of the project. It holds:
  - the program of the game;
  - `Scenes.vpack` and `Scenes.vidx`, every scene of the content folders of the project (`Project::scenes`: files ending in `.vscene`, without files and folders whose names begin with a dot), built with the component types of the game, each under its path against the folder of the project;
  - `Assets.vpack` and `Assets.vidx`, every asset that these scenes name (`assets_of_scenes`), with the settings beside an asset that the engine reads (changed by the amendment below: and every asset that the game names for the build);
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

### Amendment of 2026-12-25: the game names the assets that only its code names

Issues #1298 and #1366. It answers a part of what "Not decided here" left open: where a game says the assets that its scenes do not name. A list of scenes stays not decided.

**Why.** A game whose code loads two models by their paths was built and run without its loose files. The two models were not in the pack of assets, as the consequences below say. The build said nothing, the models were not drawn, and only the log of the running game showed why. The way around it was a second scene, never shown, that names the models. The build step has had a list for such assets since issue #457 (`more` of `SceneAssets::build_pack_files`, REQ-ASSET-012), but `Game::build_packs` gave it empty, and the list took a model without the pictures that it shows.

Ways that were weighed:

1. **A call in the setup of the game**, `Game::assets_named_by_code(names)`. The `Game` keeps the names and gives them to the build step as its list. The names are beside the code that loads the assets, so one constant can serve both. The program of the game writes the packs (question 1 above) because it knows what the game is made of; the names that its code uses are of the same kind as its component types. The project file does not change, and the editor needs nothing new.
2. **A list in the project file**, such as a section for the build with the names. It changes the format of the project file, which the editor reads and writes. The list is away from the code that names the assets, so the two drift apart, as the list of scenes of option 2.2 would. It can come later beside the call, for a project whose program is not changed.
3. **Every file of the content folders goes into the pack.** Nothing to keep up to date. A build then carries every file that the game does not use, and the source files of other tools that lie beside the assets.
4. **A scene that is never shown names the assets**, as games did until now. The build makes a runtime scene that nobody loads, and the content hides what is a list for the build.
5. **A folder or a pattern in the call**, such as every file under `Content/Models/Pickups/`, between single names and way 3. It suits a game that makes names while it runs (`Enemy1.gltf`, `Enemy2.gltf`): one line in place of a list that grows with the content. Against it: the build takes whatever lies in the folder, also the source files of other tools, as way 3 does on a smaller scale; the build step would have to list folders, and today it reads single files by name through the reader of assets, which cannot list; and a pattern that matches nothing has to be an error, or a wrong pattern is the silent failure again. It would end in the same list of names, so it can come later beside single names. Not decided here.
6. **A plugin names the assets of its own code.** The list is a field of `Game`, and a plugin is given the app only (`Plugin::build`), so a plugin whose systems load assets by name cannot say them: the game that adds the plugin gives them to the call, for example from a constant that the plugin offers. A list that plugins reach would be a resource of the app, which is new public API of the engine and a second place for the same names. No new API now. Not decided here.

**Decision: way 1.**

- `Game::assets_named_by_code(names)` takes the paths of the files against the folder of the project, as the code gives them to the engine. The names of every call are kept. A game that does not build is not changed by them.
- `Game::build_packs` gives them to the build step as its list (`more` of `SceneAssets::build_pack_files`).
- **The kind of a name is told by its ending only**, as the build step tells a model. A model of the list comes with the picture files that its materials show, and a sheet (`.vsheet`) with its picture, as those that a scene names. Every other name is the bytes of its file. `SceneAssets::build_pack_files` does this for its list, so every caller of it gets the same.
- **A name of the list is a path against the folder of the project that stays in it.** A name that is absolute, or that leaves the folder with `..`, is refused: `SceneAssetsError::OutsideTheRoot`, with the name as the game gave it and the folder. It is refused also when it comes back and names a file in the folder (`../Game/Content/Models/Coin.gltf`, or the absolute path of that file). The check reads the text of the name and never the file system: `a/../b.png` is the name `b.png`, and a link in the folder that points out of it is taken, and is packed and found under its name in the folder.
  - *Why.* A pack finds an asset by the text of its name. Under the folder every spelling of a path is one name (REQ-ASSET-002), and the reader of a pack brings the file of an asset to that name. An absolute name and a name that leaves the folder are other names, also for the same file. The list is a second copy of a name that lives in the code: the build reads the list, and the game asks with what its code has. When the two are other names for one file, the game of the project runs, because the file system finds the file, and the game of the build does not find the asset. The build cannot see it, which is the silent failure of #1298.
  - *The other choice* was to bring such a name to the path under the folder when its file is there. It is not taken. The game of the build asks for a name that leaves the folder by its own text, since the reader of a pack takes only the folder off the front of a file and does not work out `..`, so an asset packed under the path in the folder would be missed by code that uses the very text of the list. Refusing has no such case: every name that the list takes is one that the game finds.
  - *Scenes differ, on purpose.* `assets_of_scenes` takes the name in a scene as its text, also an absolute one or one that leaves the folder, and the game of the build finds the asset: a build that was moved, with the files of the project removed, loaded such pictures (checked for this amendment). That holds because a scene is the one source of its names. The build reads the name in the scene, and the game spawns the same scene and asks with the same text, so the two do not differ, with one exception for an absolute name: when the folder of the build is above the named file, the reader of a pack takes that folder off the front of the file, as the consequence below about a scene named by a path in the folder of the asset root says, and asks the pack for the rest, which it does not have. A scene names `/srv/shared/logo.png` and the build is put in `/srv`: the game asks the pack for `shared/logo.png`. This is older, and was repaired with issue #1370 (the amendment of 2026-12-26 below). The list has no such tie to the code. The rule for scenes is not changed here; what it cost was that one file that scenes name by two such names was in the pack twice, which that amendment ends.
- **A scene in the list is refused**: `SceneAssetsError::ListedScene`. The game of a build reads scenes from the pack of scenes only, which has every scene of the content folders (question 2 above). As an asset a scene would be bytes that nothing reads, and the assets that it names would not be followed.
- A name of the list whose file cannot be read fails the build: `SceneAssetsError::Listed`, "The asset '...', which the code of the game names for the build, cannot be read: ...". For a picture of a model or of a sheet, the error names the model or the sheet too. Through `Game::run` with `VIBE_BUILD_PACKS` each of these errors is the line `error: Cannot build the packs: ...` and the exit code 1, which the editor shows in the Console.
- **Everything is checked before the first file of a pack is written.** `Game::build_packs` builds every runtime scene, finds the assets of the scenes, reads and checks the list, and only then writes: first the pack of assets, which reads every file before it writes, then the pack of scenes, whose scenes are built already. A build that fails for a scene, an asset of a scene or a name of the list leaves the files of an earlier build in the folder as they were. It may still have written the runtime scenes that the build keeps in `.vibe/Built/Scenes` of the project, and it may have made the folder of the build, empty, when the file that cannot be read is not a model or a sheet: such a file is read after the folder is made. Before, the pack of scenes was written first, so a missing asset left a new pack of scenes beside an old pack of assets, and a game ran on both.

Consequences of the amendment:

- An asset that the code names and that the game did not give to the call is still not in the pack, and fails in the build when the game loads it. The build cannot find such a name: the code can make it while it runs.
- The list is in the code of the game. A change of it needs the program to be built again, which a build does anyway.
- `SceneAssetsError` has three more kinds. Code that matches every kind of it needs three more arms.
- An asset that a component type of the game names is given in the same way. The build does not read the components of the game for names. *Changed by the amendment on declared fields below.*
- A file that a listed asset of another kind names, such as a picture that a file of the game names, is not followed: the game lists it too.
- A game whose code loads a file from outside the folder of its project, or by an absolute path, cannot give that name to the list. It copies the file into the project and names it by its path there; a scene can still name such a file.
- The file system can still stop a build between its two packs, for example a full disk while the pack of scenes is written. The folder then has a new pack of assets and the pack of scenes of the earlier build. The editor's Build is not touched by this: it builds into an empty folder and removes it when a step fails.
- A picture that a model of the list shows is taken as for a model of a scene, also when the picture lies outside the folder of the project: it is in the pack under its path against the folder, which leaves it, and the game of the build asks for it by the same path.
- On a file system that ignores the case of letters, a name in another case than its file is packed under the name as it was given. This is older, holds for the names in scenes too, and is not repaired here.

The public names are for the maintainer to choose:

| Name | Other names that were weighed |
|---|---|
| `Game::assets_named_by_code` | `assets_of_the_code`, `assets_for_the_build` |
| `SceneAssetsError::Listed { name, from, error }` | `Named { name, of, error }`, as issue #1298 had it: it stood beside the struct `NamedBy`, and its neighbour is `Asset { name, from, error }`. `OfTheList` |
| `SceneAssetsError::OutsideTheRoot { name, root }` | `NotUnderTheRoot`, `OutsideTheProject` (the build step knows an asset root, not a project). An absolute name counts as outside, as `AssetPath::is_absolute` says it: a place of the file system, not one under the asset root |
| `SceneAssetsError::ListedScene { name }` | `SceneInTheList`, `NotAnAsset` |

### Amendment of 2026-12-26: a file of two names is in the pack once

Issue #1370. The amendment of 2026-12-25 left open what a build does when scenes name one file in two ways of which one is absolute or leaves the folder of the project, such as `../Elsewhere/abs.png` and the absolute path of that file. The names are two assets, and the bytes of the file were in the pack twice.

Ways that were weighed:

1. **The names stay two, and the pack has the content once.** The index of a pack says for each name where its bytes are, and two names can say the same place. The build tells the same content by its size and its hash, as it already tells whether an asset changed since the last build. The file system is not asked.
2. **The build works out that two names are one file and keeps one name.** The game of the build asks with the text of its scene, so the scenes in the pack would have to be written with the other name, or the pack would need a table from one name to the other. Whether two paths are one file is a question for the file system, with links and with the case of letters, and files that are read from memory have no answer.
3. **A warning.** It names something that the author may have wanted, and the pack stays as large.
4. **Nothing.** The pack carries the bytes twice.

**Decision: way 1.**

- Each name of a build has its own entry in the index. Content of the same size and the same hash is written once, and every entry of it has its place. The format of the pack and of its index does not change, and a game reads both as before.
- It holds for all assets, not only for one file of two names: two copies of a picture under two names in the project are in the pack once too. The content of a model is its form, so two names of a model share it when the forms are the same.
- `PACK_BUILD_VERSION` is 3, because the same files can give other bytes. The first build with this version writes the packs again. (It is 4 since #1465: more kinds of files have their kind in the index.)
- **An absolute name is found wherever the build lies.** The reader of a pack looks for the name of the file under the folder of the build first. When the pack has no such name, it looks for the whole path. So the picture `/srv/shared/logo.png` of a scene is found by a build in `/srv`.
- **The list refuses a name that begins with a drive**, such as `C:coin.gltf` or `C:/coin.gltf`, as a name outside the folder (`SceneAssetsError::OutsideTheRoot`). Windows reads `C:coin.gltf` from the current folder of the drive, though the name has no `/` at its start, so the rule for absolute names did not see it. The text is looked at, one letter and a colon at the start of the name, so the same list is refused on every system. A colon at another place stays part of a name.

Consequences of the amendment:

- A game still loads a file of two names as two assets: two handles, and its data in memory twice. To have it once, the scenes name it in one way.
- Damage to the bytes of a shared content fails every asset that has it. Before, a second copy could still be read.
- The same size and the same hash of 64 bits are taken for the same content, without comparing the bytes. Two different files of one size with one hash would be taken for one. The build has trusted the same two numbers since issue #537 for one asset against its earlier content; now it trusts them between all assets of a pack.
- One case stays: a scene names `/srv/shared/logo.png`, another asset of the project has the name `shared/logo.png`, and the build is in `/srv`. The file that the reader is asked for is then the same for both, and it gives the one of the project.

## Consequences

- A build needs Cargo for a game that is a package, as Play does, and takes minutes the first time: the release build of the game and of the engine. The packs are built by the release program, so a build costs one more start of the program.
- Every scene of the content folders goes into the pack, also one that the game does not use, and a scene that cannot be built stops the build. An asset that only the code of the game names, or a component type of the game, is not in the pack of assets, and fails in the build (changed by the amendment above: the game names such an asset for the build, and it is in the pack).
- The game of the build reads no file of the content folders: a game that opens a file of its project itself, beside the engine, does not find it, unless it is in the configuration folder.
- A scene named by a path in the folder of the asset root is now looked up in a pack by its path against that root, also in a game that is not a build. A pack whose scenes are named by absolute paths in that folder is not found any more; the packs that the engine writes are named by relative paths.
- The build is made for the machine of the editor: its system and processor. The program is copied as it is, without an icon, a bundle or a signature.
- The folder of the build is in the project. A project made in the editor gets no `.gitignore` for it; the demo has one.

## Not decided here

- Open worlds in a build: `ScenePackSettings::worlds` is not set, so a world is in the pack as one scene. Which scenes are worlds is said by the code of the game today. The mapping of a path in the asset root to its name in the pack is in `Scenes::read`; whoever builds worlds into the pack of a build moves it into the pack (`PackedScenes`), so that scenes, worlds and cells are found by the same rule.
- A list of scenes, or of assets that only the code names, in the project file.
- A way for a plugin to name the assets that its code names, and a folder or a pattern in place of single names (ways 5 and 6 of the amendment of 2026-12-25).
- Builds for other systems, a debug build, and a folder chosen by the user.
- Build and Run as one action.

### Amendment of 2026-12-26: a build reads the declared fields of the game

Issue #1473. A game can declare a field of its component as the name of an asset, and the editor then offers the files and writes the identity of the one that is chosen. The build passed over such a field, so the finished game missed an asset that the game started from the project had, and nobody was told.

`Game::build_packs` now takes the assets in these fields. The program of the game writes the packs, so it knows the types. The assets are found, checked and packed as those of the engine's components.

- **The kind is told by the ending of the file**, as for the list of the game.
- **A scene is not added.** The pack of scenes has every scene of the content folders. A scene that is not there fails the build.
- **A file that is missing fails the build** with the scene and the entity. A project with an old name in a declared field was built before, without a word, and is not built now.
- `assets_of_scenes` stays as it is: it has no types of a game. No public type or function changes.

Left out: a declared field that a scene does not have, whose value is then the default of the type in the code. This is so in a scene that was written by hand, or before the component had the field.
