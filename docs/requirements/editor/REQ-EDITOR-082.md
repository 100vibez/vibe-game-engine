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

1. Build first removes the build in `Build/`, makes the build in `.vibe/Building/`, and puts it in the place of `Build/` only when it is complete. After a build that fails or is stopped, at any step, there is no `Build/` and no `.vibe/Building/`, and Run Build refuses (REQ-EDITOR-083).
2. For a Cargo package, Build runs `cargo build --release --package <package>`, with `--bin` and `--manifest-path` when the project names them, and `--message-format=json-render-diagnostics`, in the folder of the project, with Cargo's progress line asked for (REQ-EDITOR-085); it takes the program from Cargo's messages: the one named by `bin`, or else the only one, or else the one with the name of the package. A built program that the project names is taken as it is, and refused when it is inside `Build/` or `.vibe/Building/`.
3. The program is copied, and the copy is run on the folder of the project with `VIBE_BUILD_PACKS` set to the folder where the build is made (REQ-ASSET-024), with the arguments of the project.
4. When the copy has written the four packs in this build, Build writes the project file with the section `[game]` naming the copied program and the arguments of the project, and copies the configuration folder to the place that the project file of the build names. No content folder is copied. A program that ends well without writing the packs fails the build.
5. Build returns at once; the copies and the removal of files run on a thread; the lines of each program go to the Console as for Play (REQ-EDITOR-080), apart from Cargo's messages, and the end of the build is a notice: information when the build is done, an error that begins with `The build failed` when Cargo, the copy, the program or the writing of a file fails. The editor goes on after a failure.
6. A build works on the project that was open when it started. While it runs, as while any program of the game runs, a project cannot be opened or created.
7. Build is offered in the File menu; it is not available in play mode, while a program of the game runs, or when the project names no program. Stop ends a build that runs.

## Verification

Tests named `req_editor_082_*`: in `crates/vibe-editor/tests/build_game.rs` and `crates/vibe-editor/tests/build_again.rs` with a small program (the test program itself, started again on one of its tests that acts as a game, as for Play) for criteria 1 and 3 to 7, among them a rebuild that fails, one that is stopped while the packs are written, and one whose program writes no packs, each after a build that went well, and a package that Cargo cannot find for the failure of Cargo; in `crates/vibe-editor/src/project_build.rs` and `crates/vibe-editor/src/project_build/files.rs` for the command and the messages of criterion 2, the place of the configuration and a program that is its own copy, which are checked without running a build. The build of the demo, which takes minutes, is checked by hand.
