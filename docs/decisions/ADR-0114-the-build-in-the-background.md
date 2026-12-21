# ADR-0114: The build in the background looks at the times of the game's sources twice a second, and Play takes over a build that runs

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#904) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-EDITOR-257 to REQ-EDITOR-260. Issue #862, step 5 of [ADR-0076](ADR-0076-play-in-the-viewport.md) (its decision 4.3) |

## Context

ADR-0076 decided that the editor watches the game's crate and the crates of the workspace that it depends on, and runs `cargo build` a second after the last change, at a low priority, so that Play finds the program built; on by default, with a setting to turn it off. It left open how the changes are seen, what exactly is watched, what happens to a build that runs when the sources change again or when Play is pressed, and how the priority is lowered.

What exists, checked on `develop` at 544460fd:

- Play runs `cargo build --package <package> --message-format=json-render-diagnostics` in the `dev` profile, in the folder of the project, with Cargo's progress line (`crates/vibe-editor/src/project_build.rs`, `cargo_build_command`), starts the program that Cargo says it built, and runs it first to write `Components.vtypes` unless the record in `.vibe/ComponentTypesProgram.json` says that the types are up to date (ADR-0033, amended). A program is run by `GameProcess` in a process group of its own, which Stop ends with the program `kill`, so that the editor needs no library such as `libc`.
- The editor has no watcher of files. The Assets pane reads its folders again when it is shown. No crate that watches files is in `Cargo.lock`; adding one changes `Cargo.lock`, which needs an issue of its own.
- The status bar lists the session's work in the background (`TaskList`, ADR-0070), each with a stage, units and Cancel; the session's own work is listed only after half a second (`QUIET_TIME`).
- The editor's window sleeps until input arrives or a frame is asked for (`request_repaint_after`); before this change a thread of the editor could not wake it, and an idle editor draws no frames (REQ-EDITOR-005).
- `cargo metadata --no-deps --format-version 1` describes the workspace of the demo in 35 ms; the demo's package and the 11 packages of the workspace that it depends on by a path have 637 files, apart from their tests, examples and benches.

Play after a change pays the whole build, measured below with the setting of this record off, which is Play as it was. The program that was just linked also starts slower once: in one run the program took 4 s to write the component types, against 11 to 30 ms otherwise, at a load of 8 (ADR-0076 saw 0.5 s).

## Options considered

### 1. How a change is seen

1. **The times and sizes of the files, looked at on a thread twice a second.** Portable, no dependency; a look at the 637 files of the demo takes a few milliseconds. A change is seen within half a second.
2. **A crate that asks the system** (FSEvents, inotify, ReadDirectoryChangesW). A change is seen at once, without looking; but it is a new dependency of the workspace, with code per system and its own limits (the number of inotify watches), and needs an issue of its own for `Cargo.lock`. Half a second does not matter next to the quiet second.
3. **The dep-info file of the built program** (`target/debug/<program>.d`), which lists every file that the compiler read, the files of `include_str!` among them. Exact, but there is none before the first build, and it lists the files of every dependency from outside the workspace too.

### 2. What is watched

1. **The folders of the packages, from `cargo metadata --no-deps`**: the game's package and those that it depends on by a path, for itself or its build script, and theirs in turn; every file in them apart from hidden ones, `target`, `tests`, `benches` and `examples` at the top, the folders of other packages, and the folders of the project that are not sources (content, configuration, `.vibe`, the build, `Components.vtypes`, the project file), in case the project is the folder of its package. Also the workspace's `Cargo.toml`, `Cargo.lock` and `.cargo/config.toml`. A shader read with `include_str!` from a folder of the package is seen; a change of a manifest makes the thread ask Cargo again.
2. **Only `src/` and the manifests.** Misses shaders and other files kept beside `src/`.
3. **The dep-info file**, as above.

### 3. A change while the build runs

1. **The build is ended at once, and started again a second after the last change.** The units that Cargo finished are kept by Cargo; the unit that was compiling is lost. The build never works for sources that are no longer the newest.
2. **The build runs to its end, and another follows.** No work is lost, but the end of a long build of old sources is waited for before the new one starts.

### 4. Play while the build runs

1. **Play takes the build over**: its program and the lines that it wrote so far go to Play, which reads them as if it had started the program, so that its progress and the Console are as for a build of its own. One Cargo; the build keeps its low priority, because on Unix a process cannot raise its own priority again without privileges.
2. **Play ends the build and starts its own**, at the normal priority. The units that were compiling are lost.
3. **Play starts a second Cargo**, which waits for the lock of the first (`Blocking waiting for file lock on build directory`) and then finds little to do.

### 5. The low priority

1. **The program `nice -n 10` on Unix, and the class below normal on Windows** (`BELOW_NORMAL_PRIORITY_CLASS`, a flag of the creation of the process). The compilers and the linker that Cargo starts inherit both. No library is needed, as for `kill` (ADR-0033).
2. **`setpriority` and the quality-of-service classes of macOS**, through `libc` or the system's API: a dependency of the editor, and code per system.

### 6. After the build

1. **The program writes the component types, when they are not up to date,** at the same low priority, and the editor reads them again and keeps the record of the program that wrote them (ADR-0033). Play then finds the types up to date and starts the game at once, and the slow first start of a program that was just linked is paid in the background. The Inspector knows the game's new types before Play. `Components.vtypes` is written without Play, as Update Game Components writes it.
2. **Nothing more.** Play pays the run of the types and the first start after a link.

### 7. Whether Play still asks Cargo

1. **Play runs Cargo as before**, which finds nothing to build when the build in the background was done: 0.2 to 0.9 s of Cargo's check (ADR-0076), and always right.
2. **Play starts the program at once when the build in the background is done** and nothing changed since. Faster by Cargo's check, but wrong whenever something that the watch does not see changed: an environment variable, the toolchain, a file that a build script reads from outside its package.

## Decision

Option 1 for each.

- **The watch.** A thread asks `cargo metadata --no-deps --format-version 1` (with `--manifest-path` when the section `[game]` names one, through the `cargo` that Play uses) for the packages, takes what option 2.1 says, and looks at the size and the time of the last change of every file twice a second (`LOOK_INTERVAL`). A file that changed, was added or was removed is a change, with the time at which it was seen. A changed manifest makes it ask Cargo again; when Cargo cannot describe the workspace, the Console says so once, and the thread asks again five seconds later. The first look is the start, as the project opens or the setting is turned on: the build is due a second after it, as after a change, so that a program that is missing or older than its sources is built before Play (amended by issue #1026, REQ-EDITOR-274; first nothing was built for it, and the first Play after opening the demo waited 106 s for 389 crates). A build that only finds the program up to date stays out of the task list: it is listed once Cargo says that a unit compiles.
- **The build.** One second after the last change (`BUILD_QUIET_TIME`), when no program of the game runs and the editor is not in play mode, the session runs Play's command at the low priority of decision 5, as a program of its own process group. A change while it runs ends it, and it starts again a second after the last change. When Cargo ended well, the program that it built writes the component types unless they are up to date (option 6.1).
- **Play and Build.** Play, and Update Game Components, take a Cargo that runs over when the sources did not change since it started (option 4.1); otherwise, and for the run of the types, Play ends it and builds itself. Play still runs Cargo when no build runs (option 7.1). Every other program of the game that the session starts (Build, Run Build) ends a build that runs, which is due again once they end.
- **What the user sees.** "Background Build" in the task list of the status bar, from half a second after it started, with its stage, what compiles, the units and Cancel; nothing when it went well; one toast "Background Build failed" with the first error when it failed, which closes the toast of the failure before, and which a build that goes well closes. The error output of a build that failed is in the Console.
- **Frames.** An editor in which nothing happens draws nothing (REQ-EDITOR-005, REQ-EDITOR-095). The thread wakes the window when it has something to say, a change or a failure, through the event loop's proxy (`EventLoopProxy`, a user event of the window's loop, given to the session as `BuildWaker`). The session then asks for a frame when the build is due, and every tenth of a second while a build runs, to show its progress; with nothing changing it asks for none.
- **The setting.** `play.build_in_background` of the preferences, on by default, "Build in the Background" in the Settings menu of the top bar. Off ends the build and the watch.

The public names are for the maintainer to choose: `EditorSession::builds_in_background`, `set_build_in_background`, `background_build_watches`, `background_build_runs`, `background_build_wake`, `set_background_build_waker`, `BuildWaker`, `BUILD_QUIET_TIME`, `BACKGROUND_BUILD`, and `PlayPreferences::build_in_background`.

### Measurements

On the M5 (10 cores), the demo with its fetched content, its program built; the machine was shared with other sessions, and the load is given. The editor ran with the demo's project open and its scene `Courtyard`; the source was changed, the editor went on for 30 seconds, and then Play was pressed through `EditorSession::play`. The time is from Play to the line with which the game says that its window shows its first picture (ADR-0042, with "Play in a Window", so that the editor's own window plays no part). Off is Play as it was; on is the build in the background. Runs of off and on took turns.

| Change 30 s before Play | Off | On | Load |
|---|---|---|---|
| A comment at the end of `demo/game/src/main.rs` | 1.86, 1.53, 1.60 s | 1.47, 1.19, 1.20 s | 8 to 46 |
| A comment at the end of `crates/vibe-engine/src/lib.rs` | 2.92, 2.09, 4.75 s | 0.98, 0.99, 1.34 s | 6 to 19 |
| A function at the end of `crates/vibe-renderer/src/lib.rs` | 6.38, 7.89 s | 1.03, 1.55 s | 16 to 22 |

With the build in the background, Play after a change takes as long as Play with nothing to build: Cargo's check, and the start of the game. The first on run of the demo game ran while a `cargo clippy` of the workspace ran beside it.

## Consequences

- Play after an edit made a while before costs one check of Cargo and the start of the game, as with nothing to build.
- The CPU builds while the user edits code, at a low priority; a laptop on battery uses more. The setting turns it off.
- `Components.vtypes`, a file kept in git, is written after a build in the background when the types changed, without Play; the Inspector offers the new types at once.
- With nothing changing, the watch costs a look at the files twice a second on its thread, and no frame of the window.
- A change is seen within half a second and built a second later; a change outside what is watched (an environment variable, a file outside the packages that a build script reads) is not built in the background, and Play's own Cargo builds it as before.
- The Cargo that Play takes over keeps its low priority; on a machine that is otherwise idle that costs nothing.
- An editor of code that saves on every key starts and ends many builds; the quiet second keeps that to one build per pause.

## Not decided here

- Building in the background for File > Build, in the `release` profile.
- Hot reloading of the game's code into the running game (issue #864 studies how a change of a scene reaches the running game).
