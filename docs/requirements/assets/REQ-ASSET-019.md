# REQ-ASSET-019: A game opens a project from its folder or its project file

| Field | Value |
|---|---|
| ID | REQ-ASSET-019 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #561; `docs/decisions/ADR-0023-demo-and-game-projects.md`; G2 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-assets` |

## Requirement

The engine SHALL read a project from the path that a game gives, which is the folder of the project or its project file, without writing anything into the project.

## Rationale

Only the editor read the project file (`ProjectState::load` in `crates/vibe-editor/src/project.rs`), and it makes the folder `.vibe/` in the project when it does. A game that runs a project made in the editor has to read the same file, and a game must not change the folder it runs from, which may be read-only once the game is installed.

## Acceptance criteria

1. A folder that has one project file (`<name>.vproject`, REQ-ASSET-015) opens, and gives the name of the project, its project file, its folder and its content folders against that folder.
2. The path of the project file itself opens the same project.
3. A path that does not exist, a folder without a project file and a file that is not a project file are the error `NotFound` with that path. A folder with two project files is the error `SeveralProjectFiles`.
4. Opening a project changes no file and makes no file or folder in it.
5. The folder of an opened project is an absolute path.

## Verification

Tests named `req_asset_019_*` in `crates/vibe-assets/tests/project_open.rs`, on projects in a temporary folder. Criterion 4 compares the list of everything under the folder, and the bytes of the project file, before and after.

## Notes

The engine does not search for a project, in the working folder or next to the executable (ADR-0023, question 2). The game names it.

A relative path is made absolute against the working folder when the project is opened, so a later change of the working folder does not change where the project is.

**As built (issue #561).** `Project::open` in `crates/vibe-assets/src/project/open.rs`.
