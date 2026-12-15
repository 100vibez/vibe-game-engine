# REQ-EDITOR-260: A setting turns the build in the background off; it is on by default

| Field | Value |
|---|---|
| ID | REQ-EDITOR-260 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #862; ADR-0076, decision 4.3 (on by default, with a setting, agreed by the maintainer) |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL build the game in the background (REQ-EDITOR-257) while the preference `play.build_in_background` is on, which it is by default and in preferences written before it existed, and SHALL offer it as "Build in the Background" in the Settings menu of the top bar; turned off, nothing SHALL be watched or built in the background.

## Rationale

A build uses the CPU while the user works, which a user on a laptop on battery, or one who builds outside the editor, may not want. The maintainer agreed to have it on by default, with a setting to turn it off (ADR-0076).

## Acceptance criteria

1. The default preferences, and preferences without the field, have the build in the background on.
2. Settings > Build in the Background is shown selected while it is on; a click turns it off or on, and the preferences are saved.
3. Turning it off ends a build that runs and the watch of the sources; a change of a source then starts no build, and the editor asks for no frames for it.

## Verification

| Criterion | Test |
|---|---|
| 1 | `req_editor_260_the_game_is_built_in_the_background_by_default` in `crates/vibe-editor/src/preferences/play.rs` |
| 2 | `req_editor_260_settings_turns_the_build_in_the_background_off` in `crates/vibe-editor/tests/top_bar.rs` |
| 3 | `req_editor_260_with_the_setting_off_nothing_is_built` in `crates/vibe-editor/tests/play_game/background.rs` |
