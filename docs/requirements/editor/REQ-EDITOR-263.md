# REQ-EDITOR-263: Play gives a game built for development the folder of its renderer's shaders

| Field | Value |
|---|---|
| ID | REQ-EDITOR-263 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #926; ADR-0115, option 7.4 and step 7; ADR-0120 |
| Crates | `vibe-editor` |

## Requirement

Play SHALL start the program of the game with `VIBE_SHADER_SOURCES` set to the folder `src/shaders` of the renderer that Cargo built for it, when Cargo built that renderer from a folder of sources with debug assertions and the folder exists, and SHALL start it without the variable otherwise.

## Rationale

With the variable, a game built for development reads its shaders from the sources and follows their changes (REQ-RND-074), so a change of a shader during Play is in the Viewport a moment after it is saved, with no build. The folder must be the one the program was built from: a renderer from a registry, a program that Play did not build, or a build without debug assertions has no folder to read.

## Acceptance criteria

1. A message of Cargo for the library `vibe_renderer` of a package given by a path, built with debug assertions, gives the folder `src/shaders` beside its manifest; one built without debug assertions, one of a package from a registry, and one of another library give none.
2. Play keeps the folder from the messages of the build that it runs or takes over, and the program of the game, in the Viewport or in a window, gets the variable with that folder.
3. A program that the project names as built, without Cargo, a folder that does not exist, and the run that writes the component types get no variable, also when the editor's own environment has one.
4. A change of a shader during Play starts no build in the background while the game runs; the build follows after Stop (REQ-EDITOR-257), so that the program has the changed shaders.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_263_the_shaders_of_a_renderer_built_for_development_are_found` in `crates/vibe-editor/src/project_build/shaders.rs` |
| 2 | `req_editor_263_play_keeps_the_shaders_of_the_renderer_that_cargo_built` in `crates/vibe-editor/src/session/game_start.rs` |
| 2, 3 | `req_editor_263_play_gives_the_game_the_folder_only_when_it_exists` in `crates/vibe-editor/src/project_build/shaders.rs` |
| 4 | Inspection: `update_background_build` in `crates/vibe-editor/src/session/background_build/mod.rs` starts a build only while no program of the game runs and the editor is not in play mode (REQ-EDITOR-257, criterion 5) |
