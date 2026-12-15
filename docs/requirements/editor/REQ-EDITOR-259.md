# REQ-EDITOR-259: The build in the background is quiet: listed while it runs, one toast when it fails

| Field | Value |
|---|---|
| ID | REQ-EDITOR-259 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #862; ADR-0076, decision 4.3; ADR-0070; ADR-0114 |
| Crates | `vibe-editor` |

## Requirement

The build in the background SHALL show in the task list of the status bar while it runs, post no toast and write nothing to the Console when it goes well, and post one toast with the first error when it fails, which replaces the toast of the failure before and closes when a later build goes well.

## Rationale

The user did not ask for the build: it runs because code was saved, often many times an hour. A toast for each build that went well would be noise; a build that fails is something to know before Play, and an edit that fails again and again must not pile up toasts.

## Acceptance criteria

1. While it runs, the task list shows "Background Build" with its stage ("Compiling the game in the background", "Waiting for another build to finish" or "Writing the component types in the background"), so that it is not taken for Play, what Cargo compiles, its units and Cancel, from half a second after it started (`QUIET_TIME`), as the session's own work does (REQ-EDITOR-190).
2. A build that goes well posts no toast and no notice of the Console.
3. A build that fails posts one toast of the level Error, "Background Build failed", whose line says how Cargo or the program ended and whose box has the first error with its place, and whose link shows it in the Console; the error output of the build is in the Console.
4. A build that fails again closes the toast of the failure before; a build that goes well closes it.
5. Cancel ends the build; the next change starts it again.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_257_a_second_edit_starts_the_build_again` and `req_editor_258_play_during_a_build_waits_for_it` in `crates/vibe-editor/tests/play_game/background.rs` (the task is listed); screenshot of the editor with the demo |
| 2 | `req_editor_257_an_edit_starts_the_build_after_the_quiet_second` |
| 3, 4 | `req_editor_259_a_build_that_fails_is_one_toast_with_its_first_error` |
| 5 | Inspection of `read_background_run` in `crates/vibe-editor/src/session/background_build/mod.rs` |
