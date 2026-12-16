# REQ-EDITOR-257: The editor builds the game in the background a second after its sources change

| Field | Value |
|---|---|
| ID | REQ-EDITOR-257 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #862; ADR-0076, decision 4.3 and step 5; ADR-0114 |
| Crates | `vibe-editor` |

## Requirement

While a project whose game is a Cargo package is open, the editor SHALL watch the sources of the game and, one second after the last change that it saw, run the `cargo build` of Play at a low priority, and then the program that it built to write the component types when they are not up to date; a change while the build runs SHALL stop it and start it again one second after the last change; and no build SHALL start while a program of the game runs or in play mode.

## Rationale

Pressing Play after a change of code paid the whole build: from Play to the game's first picture 1.5 to 1.9 seconds after a change of the demo game, 2.1 to 4.8 seconds after a change of `vibe-engine` and 6.4 to 7.9 seconds after one of `vibe-renderer`, against 1.0 to 1.5 seconds with the build in the background (ADR-0114, measured on the M5), and 8 to 14 seconds were felt in the review that led to ADR-0076. The user usually changes code a while before pressing Play; building during that time lets Play find the program built (ADR-0076, decision 4.3). The program that was just linked also starts slower once, by up to several seconds under load; writing the component types in the background pays that start too.

## Acceptance criteria

1. The sources are the folder of the game's package and of each package that it depends on by a path (not for its tests), as `cargo metadata --no-deps` describes them, without hidden files and folders, `target`, `tests`, `benches` and `examples` at the top of a package, the folders of other packages, and the content, configuration, `.vibe` and build folders of the project; and the workspace's `Cargo.toml`, `Cargo.lock` and `.cargo/config.toml`. A file that is changed, added or removed is a change.
2. The build starts no sooner than one second after the change, with the command of Play (`cargo build --package <package> --message-format=json-render-diagnostics`, the `dev` profile, the folder of the project), under `nice -n 10` on Unix and with the class below normal on Windows.
3. After a build that went well, the program writes `Components.vtypes`, unless Play would find the types up to date (ADR-0033), and the editor reads them again and keeps the record of the program that wrote them.
4. A change while the build or the program runs ends it and the programs that it started; the build starts again one second after the last change.
5. While Play, Build, Run Build or Update Game Components runs a program, or in play mode, no build starts; a change made meanwhile is built once they have ended. Play's and Build's own programs stop a build that runs when they start.
6. ~~Nothing is built when the watch starts, only after a change that it saw.~~ Replaced by REQ-EDITOR-274: the start of the watch makes the build due as a change does.
7. While nothing changes, the watch and the build ask for no frame of the window; the watch wakes the window when it sees a change, and the window draws while a build is due or runs.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_257_the_game_and_the_packages_it_depends_on_by_a_path_are_watched` and `req_editor_257_a_look_takes_the_sources_and_leaves_out_what_is_not_built` in `crates/vibe-editor/src/session/background_build/sources.rs` |
| 2, 3, 6 | `req_editor_257_an_edit_starts_the_build_after_the_quiet_second` in `crates/vibe-editor/tests/play_game/background.rs`; `req_editor_257_the_build_runs_under_nice_with_the_command_of_play` in `crates/vibe-editor/src/session/background_build/run.rs` |
| 4 | `req_editor_257_a_second_edit_starts_the_build_again` |
| 5 | `req_editor_258_play_during_a_build_waits_for_it` (Play takes the build over); inspection of `yield_background_build` in `crates/vibe-editor/src/session/background_build/mod.rs` |
| 7 | `req_editor_257_idle_window_with_a_watched_game_draws_no_frames` in `crates/vibe-editor/tests/window.rs`; `req_editor_257_an_edit_starts_the_build_after_the_quiet_second` (the watch wakes the window by itself) |

## Notes

The setting that turns it off is REQ-EDITOR-260; Play during a build is REQ-EDITOR-258; how the build shows is REQ-EDITOR-259.
