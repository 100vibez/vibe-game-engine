# REQ-EDITOR-078: Play writes the open scene and starts the program of the game on it

| Field | Value |
|---|---|
| ID | REQ-EDITOR-078 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #608, issue #809; ADR-0028; `docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md` |
| Crates | `vibe-editor` |

## Requirement

When the project names the program of its game, Play SHALL write the active scene, as it is in the editor, into the project's `.vibe/` folder, and SHALL start the program of the game on that file, without waiting for the program.

## Rationale

The editor's play mode kept a copy of the scene and refused changes, and ran nothing: no physics and no system of the game. ADR-0028 decided that play mode starts the program of the game on the open scene, so that the game is tried where it is made and a crash of the game is not a crash of the editor (line G8 of `devlog/roadmap/demo-game.md`).

## Acceptance criteria

1. Play writes the active scene into `.vibe/Play/` of the project, with the name of the file of the scene, or `Untitled.vscene` for a scene without a file. The written scene equals the scene in the editor, with its unsaved changes. With several scenes open, it is the scene of the active tab.
2. Play first runs the program with `VIBE_WRITE_COMPONENT_TYPES` set to `Components.vtypes` of the project (REQ-EDITOR-081), unless the types are up to date (REQ-EDITOR-230), and when that ends well, or at once when they are up to date, runs it with `VIBE_START_SCENE` set to the scene written at Play (REQ-ASSET-023), also when the scene was saved under another name in between.
3. A Cargo package is built once per Play, before either run, as `cargo build --package <package>` in the `dev` profile, with `--bin` and `--manifest-path` when the project names them, with `--message-format=json-render-diagnostics`, in the folder of the project, and with Cargo's progress line asked for (REQ-EDITOR-085). The program that runs is the one that Cargo's messages say it built (`compiler-artifact` of a target `bin`, its `executable`): the one named `bin`, or else the only one, or else the one with the name of the package. The messages are not shown in the Console. A built program is run as it is. The program gets the folder of the project as its first argument, then the arguments of the project file, and runs in the folder of the project. The folder and the files that the variables name are absolute, also when the project was opened by a relative path.
4. Play enters play mode at once, as before (REQ-EDITOR-044, REQ-EDITOR-045), and the editor goes on while the program builds and runs.
5. Play is not available while a program of the game runs.
6. Without a project, or with a project that names no program, Play enters play mode as before and warns that the game is not run.

## Verification

Tests named `req_editor_078_*`: in `crates/vibe-editor/tests/play_game/` with a small program (`active_tab.rs` for the scene of the active tab among several, saved, unsaved and untitled) (the test program itself, started again on one of its tests that acts as a game); in `crates/vibe-editor/tests/play_game/cargo.rs` on Unix with a script that acts as Cargo, for the one build of criterion 3, its arguments and the program that Cargo says it built; in `crates/vibe-editor/src/game_process.rs` and `crates/vibe-editor/src/project_build.rs` for the commands of criterion 3.

## Notes

The scene in the editor is not changed by Play; Stop puts back what Play kept, as before. The program is `cargo` from the environment variable `CARGO` when it is set, or else from the path. Play of the demo, `demo/project`, runs `cargo build --package vibe-demo` in the repository and starts `target/debug/vibe-demo`; it is checked by hand, because the build of the demo takes minutes. Until issue #809 Play ran the program through `cargo run`, twice: Cargo's check that nothing has to be built was paid before each run.

In the second user review (#851), Play with the Room active showed the Courtyard after 19 seconds. The editor wrote the Room and the game started on it (its log says `Starting on the scene .../.vibe/Play/Room.vscene`). The door of the Room, 7 m ahead of the player, is a `LevelExit` to the Courtyard and the only way there, and only keys make the player walk: the player went through it with input that was not meant for the game. The window of the game read the motion of the mouse over other windows, which turned the view, and it takes the focus, and so the keys, when it opens. REQ-INPUT-018 holds the motion back until the player clicks into the window.
