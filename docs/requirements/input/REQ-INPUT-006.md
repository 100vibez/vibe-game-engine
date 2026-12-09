# REQ-INPUT-006: The `InputActions` resource exists in every app

| Field | Value |
|---|---|
| ID | REQ-INPUT-006 |
| Area | Input |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #51; `App::new` in `crates/vibe-core/src/app.rs`; `crates/vibe-input/src/action.rs` |
| Crates | `vibe-core` |

## Requirement

The engine SHALL insert an empty `InputActions` resource wherever it inserts the `Keyboard`, `Mouse` and `Touches` resources.

## Rationale

`InputActions` derives `Resource` and is exported by the prelude of `vibe-engine` next to `Keyboard`, `Mouse` and `Touches`. `App::new` inserts those three and not `InputActions`, and no plugin inserts it. A system with a `Res<InputActions>` or `ResMut<InputActions>` parameter, which is what `crates/vibe-input/README.md` shows, panics when it runs unless the game inserted the resource itself.

## Acceptance criteria

1. `App::new()` gives a world that contains an `InputActions` resource with no actions.
2. A system with a `ResMut<InputActions>` parameter runs in a new `App` without a panic and can add an action.
3. An action added in one frame is still present in the next frame.
4. An `InputActions` that the game inserts with `App::insert_resource` or `Game::resource` replaces the empty one and is not replaced by the engine afterwards.

## Verification

To be written. Unit tests in the test module of `crates/vibe-core/src/app.rs`, named `req_input_006_*`, that build an `App`, call `App::update` and read the resource.

## Notes

Design choice: the engine inserts the resource. The alternative is to leave it to the game and say so in the documentation, or to take `InputActions` out of the prelude. Inserting it is chosen because the other three input resources are inserted, and an empty action map costs nothing.

The methods `InputActions::pressed`, `just_pressed` and `just_released` take the keyboard, the mouse and the touches as arguments. The example in `crates/vibe-input/README.md` calls `actions.bind(...)` and `actions.pressed("name")` with one argument; neither exists. That is an error of the README and is not part of this requirement.
