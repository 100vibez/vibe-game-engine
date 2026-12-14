# REQ-ASSET-026: A built program finds the project beside it

| Field | Value |
|---|---|
| ID | REQ-ASSET-026 |
| Area | Assets |
| Priority | Medium |
| Status | Verified |
| Source | Issue #623; `docs/decisions/ADR-0034-a-build-of-the-project.md`; ADR-0023 |
| Crates | `vibe-assets`, `vibe-demo` |

## Requirement

The engine SHALL give a program the folder beside it when that folder has one project file, so that a build started without an argument runs the project that it is in.

## Rationale

A game finds its project by an argument (ADR-0023), and the demo falls back to the folder of the repository that it was built in, which a build moved to another machine or started by a double click does not have. A build has its project file beside its program (ADR-0034), as Unity and Unreal find their data beside the executable.

## Acceptance criteria

1. `project_beside(program)` gives the folder of `program` when that folder has exactly one project file, and `None` when it has none or several.
2. `project_beside_program` does the same for the program of the running process.
3. The demo runs the project of its first argument; without one, the project beside its program; without that, the project of the repository.

## Verification

`req_asset_026_a_program_finds_the_project_beside_it` in `crates/vibe-assets/src/project/packs.rs` checks criterion 1. Criterion 3 is checked by `the_project_folder_is_the_argument_or_the_one_of_the_repository` in `demo/game/tests/start.rs` for the argument and the repository, and by hand: the build of the demo, started without an argument from another folder, ran the courtyard of the build. Criterion 2 is by inspection.
