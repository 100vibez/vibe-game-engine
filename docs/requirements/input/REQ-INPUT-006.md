# REQ-INPUT-006: The `InputActions` resource exists wherever the input state does

| Field | Value |
|---|---|
| ID | REQ-INPUT-006 |
| Area | Input |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #51; `App::new` in `crates/vibe-core/src/app.rs`; `crates/vibe-input/src/action.rs` |
| Crates | `vibe-input` |

## Requirement

`InputPlugin` SHALL insert an empty `InputActions` resource together with the `Keyboard`, `Mouse` and `Touches` resources.

## Rationale

`InputActions` derives `Resource` and is exported by the prelude of `vibe-engine` next to `Keyboard`, `Mouse` and `Touches`. When issue #51 was written, `App::new` inserted those three and not `InputActions`, and no plugin inserted it. A system with a `Res<InputActions>` or `ResMut<InputActions>` parameter, which is what `crates/vibe-input/README.md` shows, panicked when it ran unless the game inserted the resource itself.

## Acceptance criteria

1. An `App` with `InputPlugin` has an `InputActions` resource with no actions.
2. A system with a `ResMut<InputActions>` parameter runs in an `App` with `InputPlugin` without a panic and can add an action.
3. An action added in one frame is still present in the next frame.
4. An `InputActions` that the game inserts with `App::insert_resource` or `Game::resource`, before or after `InputPlugin` is added, replaces the empty one and is not replaced by the engine afterwards.

## Verification

Integration tests in `crates/vibe-input/tests/`, named `req_input_006_*`, that build an `App` with `InputPlugin`, call `App::update` and read the resource. That the resource is there at all is already checked by `req_core_013_the_plugin_adds_the_input_resources` in `crates/vibe-input/tests/systems.rs`. The example of `crates/vibe-input/README.md` is compiled and run as a doctest: a startup system with `ResMut<InputActions>` adds an action in an `App` with `InputPlugin`, without a panic.

Tests: `req_input_006_the_plugin_adds_input_actions_without_actions` (criterion 1), `req_input_006_an_action_that_a_system_adds_stays_for_the_next_frames` (criteria 2 and 3) and `req_input_006_an_input_actions_of_the_game_is_kept` (criterion 4, with `App::insert_resource` before and after the plugin) in `crates/vibe-input/tests/actions.rs`, and `req_input_006_the_input_actions_of_a_game_is_kept` (criterion 4, with `Game::resource`) in `crates/vibe-engine/tests/input_actions.rs`.

**Not covered by a test yet (#495):** criterion 1: that the resource has no actions at all. `InputActions` has no way to count or list its actions, so the test checks only that the names of the examples are not there.

## Notes

Design choice: the engine inserts the resource. The alternative is to leave it to the game and say so in the documentation, or to take `InputActions` out of the prelude. Inserting it is chosen because the other three input resources are inserted, and an empty action map costs nothing.

`InputPlugin` (`crates/vibe-input/src/systems.rs`) inserts the four resources with `init_resource`, which keeps one the app already has, since REQ-CORE-013. `DefaultPlugins` adds `InputPlugin`, so a game built with `Game` has the resource.
