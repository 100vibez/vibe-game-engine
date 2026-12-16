# REQ-EDITOR-274: The editor builds the game in the background when a project opens

| Field | Value |
|---|---|
| ID | REQ-EDITOR-274 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #1026, found in the third user review; ADR-0114, amended |
| Crates | `vibe-editor` |

## Requirement

When the build in the background starts to watch the sources of a game, because a project whose game is a Cargo package opened or because the setting was turned on, the editor SHALL start the build in the background as after a change, so that Play finds the program built or takes over the build that runs; a build that compiles nothing SHALL not be shown.

## Rationale

The first Play after opening the demo waited 106 seconds while Cargo compiled 389 crates (third user review, develop at ec409a17). The build in the background started only a second after a change of the sources (REQ-EDITOR-257), so a project opened with no built or a stale program started nothing, and Play paid the whole build. The user usually looks at the scenes for a while after opening a project before pressing Play; building in that time lets Play find the program built. When the program is up to date, Cargo only checks it, in a fraction of a second: a line in the task list for that would be noise.

## Acceptance criteria

1. Once the watch has looked at the sources after the project opened, the build starts one second later (`BUILD_QUIET_TIME`), with no change of the sources, with the command and the low priority of REQ-EDITOR-257, and is followed by the program that writes the component types when they are not up to date.
2. Turning the setting on (REQ-EDITOR-260) with a project open starts the build in the same way; with the setting off, opening a project starts no build.
3. The project opens as before: the build starts after the project has opened, on its own process, and the editor does not wait for it.
4. The task list shows the build only once Cargo compiles a unit (a status line `Compiling` or a `compiler-artifact` message with `"fresh": false`), from half a second after it started (REQ-EDITOR-259); a build that only finds the program up to date is never listed.
5. Play pressed while this build runs takes it over (REQ-EDITOR-258): no second Cargo starts, and the game starts when the build has ended.
6. No build starts while a program of the game runs or in play mode; Play pressed before the build started runs its own Cargo, and the build is then not due any more.

## Verification

| Criterion | Test |
|---|---|
| 1, 3 | `req_editor_274_opening_a_project_starts_the_build` in `crates/vibe-editor/tests/play_game/opening_build.rs` |
| 2 | `req_editor_274_with_the_setting_off_opening_builds_nothing_until_it_is_turned_on` |
| 4 | `req_editor_274_a_build_that_compiles_nothing_is_not_listed`; `req_editor_274_cargo_says_whether_a_unit_compiled` in `crates/vibe-editor/src/cargo_output.rs` |
| 5 | `req_editor_274_play_during_the_opening_build_waits_for_it` |
| 6 | Inspection of `update_background_build` and `yield_background_build` in `crates/vibe-editor/src/session/background_build/mod.rs` |
| 1 to 5 | The time from opening the demo with an empty build folder to Play's first picture, measured in ADR-0114 |

## Notes

This replaces criterion 6 of REQ-EDITOR-257, which said that nothing is built when the watch starts.
