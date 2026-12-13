//! The actions of the demo and the keys and buttons that they have by default.
//!
//! The player changes them in the file `Bindings.json` in the folder `Config` of the project,
//! which the demo reads over its defaults (`InputActions::apply_file`).

use std::path::PathBuf;

use vibe_engine::assets::project::Project;
use vibe_engine::input::ActionBindings;
use vibe_engine::prelude::*;

/// Walks: x to the right, y ahead.
pub const MOVE: &str = "Move";
/// Turns the view: x to the right, y up, in radians.
pub const LOOK: &str = "Look";
/// Jumps.
pub const JUMP: &str = "Jump";
/// Picks up the thing in the view, or drops the thing that the player carries.
pub const USE: &str = "Use";
/// Throws the thing that the player carries.
pub const THROW: &str = "Throw";

/// The name of the file of bindings in the folder `Config` of the project.
pub const BINDINGS_FILE: &str = "Bindings.json";

/// How far the view turns for each unit that the mouse moves, in radians.
pub const LOOK_SENSITIVITY: f32 = 0.002;

/// The actions of the demo with their default keys and buttons.
#[must_use]
pub fn default_bindings() -> InputActions {
    let mut actions = InputActions::new();
    let walk = ActionBindings::new()
        .with_vector(KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D)
        .with_vector(
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
        );
    actions.add_action(MOVE, walk);
    let look = ActionBindings::new().with_mouse_motion(LOOK_SENSITIVITY);
    actions.add_action(LOOK, look);
    actions.add_action(JUMP, ActionBindings::new().with_key(KeyCode::Space));
    let use_thing = ActionBindings::new()
        .with_key(KeyCode::E)
        .with_mouse_button(MouseButton::Left);
    actions.add_action(USE, use_thing);
    let throw = ActionBindings::new()
        .with_key(KeyCode::F)
        .with_mouse_button(MouseButton::Right);
    actions.add_action(THROW, throw);
    actions
}

/// The file of bindings of a project.
#[must_use]
pub fn bindings_file(project: &Project) -> PathBuf {
    project.paths().config_dir.join(BINDINGS_FILE)
}

/// The defaults, with the bindings of the file of the project over them. A file that is
/// missing or bad leaves the defaults, and the reason is in the log.
#[must_use]
pub fn bindings_of(project: &Project) -> InputActions {
    let mut actions = default_bindings();
    // The reason is in the log already; the defaults stay.
    let _ = actions.apply_file(bindings_file(project));
    actions
}
