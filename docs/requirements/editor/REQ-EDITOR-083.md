# REQ-EDITOR-083: Run Build starts the game of the build

| Field | Value |
|---|---|
| ID | REQ-EDITOR-083 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #623; `docs/decisions/ADR-0034-a-build-of-the-project.md`; G9 of `devlog/roadmap/demo-game.md` |
| Crates | `vibe-editor` |

## Requirement

Run Build SHALL start the program that the project file of the build names, on the folder of the build, so that the game runs from its packs as players get it.

## Rationale

M2 of the demo plan checks that the courtyard runs the same from the editor and from the build. Unity's Build and Run and Godot's one-click deploy start the built game from the editor (ADR-0034).

## Acceptance criteria

1. Run Build starts the program that `[game]` of the project file in `Build/` names, with the folder of the build as its first argument and the arguments of that file, in the folder of the build, without `VIBE_START_SCENE`, `VIBE_WRITE_COMPONENT_TYPES` and `VIBE_BUILD_PACKS`.
2. The game starts on the start scene of the project, read from the packs (REQ-ASSET-025), also when the content folders of the project are gone.
3. The editor stays in edit mode; the lines of the game go to the Console, its end is a notice, and Stop ends it.
4. Without a build that has its packs, Run Build warns that the project has to be built first, and starts nothing. It is offered in the File menu, and is not available in play mode or while a program of the game runs.

## Verification

`req_editor_083_run_starts_the_build_on_its_start_scene_from_the_packs` in `crates/vibe-editor/tests/build_game.rs` builds a project, removes its content folder and runs the build: the program, the test program acting as a game, puts the game together without a window and says which entities the start scene has. `req_editor_082_the_file_menu_builds_and_runs` checks the items of the File menu. The demo is run from its build by hand.
