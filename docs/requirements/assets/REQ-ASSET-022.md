# REQ-ASSET-022: The project file names the program of the game

| Field | Value |
|---|---|
| ID | REQ-ASSET-022 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #608; `docs/decisions/ADR-0033-play-starts-the-program-of-the-game.md`; G8 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-assets` |

## Requirement

The project file SHALL be able to name the program of the game of the project, in a section `[game]`, as either a Cargo package or a built program, so that the editor can start the game without being told how.

## Rationale

ADR-0028 decided that play mode starts the program of the game, and that the same program writes the component types; it left open where the project names the program. No section of the project file named one, so the editor could not start the game of a project.

## Acceptance criteria

1. The section `[game]` has the keys `package`, `bin`, `manifest`, `program` and `arguments`, each of them optional. `ProjectDescriptor::game` holds it.
2. A project file that is saved and loaded again has the same section, with every key.
3. A project file without the section loads, with no section, and is saved without one.
4. `GameConfig::program_in(root)` gives a Cargo package with its `bin` and its `manifest` made absolute against `root`, or a built program made absolute against `root`. An absolute path stays as it is.
5. A section that names both a package and a program, or neither, is an error that says so. A key with an empty text, or only spaces, names nothing.
6. The project file of the demo, `demo/project/Demo.vproject`, names the package `vibe-demo`.

## Verification

Tests in `crates/vibe-assets/src/project/game.rs`, named `req_asset_022_*`. Criterion 6 loads the project file of the demo.

## Notes

How the editor starts the program, with which arguments and in which folder, is REQ-EDITOR-078. The section is read by the editor only; the engine reads no part of it.
