# REQ-EDITOR-082: Build makes a folder with the program, the packs and the project file

| Field | Value |
|---|---|
| ID | REQ-EDITOR-082 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #623; `docs/decisions/ADR-0034-a-build-of-the-project.md`; G9 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-editor` |

## Requirement

When the project names the program of its game, Build SHALL make the folder `Build/` of the project hold the release program of the game, the packs of the project written by that program, and a project file that names the program, without waiting for the programs that it runs.

## Rationale

The demo had to be run from the editor or with `cargo run`; there was no way to get the game as players get it (line G9 of `devlog/roadmap/demo-game.md`). Godot's export, Unity's Build and Fyrox's export each put the program and the data of the game into one folder (ADR-0034). A release build takes minutes, so the editor has to go on while it runs, as it does for Play (REQ-EDITOR-078).

## Acceptance criteria

1. For a Cargo package, Build runs `cargo build --release --package <package>`, with `--bin` and `--manifest-path` when the project names them, and `--message-format=json-render-diagnostics`, in the folder of the project; it takes the program from Cargo's messages: the one named by `bin`, or else the only one, or else the one with the name of the package. A built program that the project names is taken as it is.
2. The program is copied into `Build/`, and the copy is run on the folder of the project with `VIBE_BUILD_PACKS` set to `Build/` (REQ-ASSET-024), with the arguments of the project.
3. When the packs are there, Build writes the project file into `Build/` with the section `[game]` naming the copied program and the arguments of the project, and copies the configuration folder. No content folder is copied.
4. Build returns at once; the lines of each program go to the Console as for Play (REQ-EDITOR-080), apart from Cargo's messages, and the end of the build is a notice: information when the build is done, an error that begins with `The build failed` when Cargo, the copy, the program or the writing of a file fails. The editor goes on after a failure.
5. Build is offered in the File menu; it is not available in play mode, while a program of the game runs, or when the project names no program. Stop ends a build that runs.

## Verification

Tests named `req_editor_082_*`: in `crates/vibe-editor/tests/build_game.rs` with a small program (the test program itself, started again on one of its tests that acts as a game, as for Play) for criteria 2 to 5, and a package that Cargo cannot find for the failure of Cargo; in `crates/vibe-editor/src/project_build.rs` for the command and the messages of criterion 1, which are checked without running a build. The build of the demo, which takes minutes, is checked by hand.
