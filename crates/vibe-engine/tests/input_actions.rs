//! The `InputActions` that a game gives with `Game::resource` is the one its systems get
//! (REQ-INPUT-006, criterion 4).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run with
//! `App::update`.

use vibe_engine::core::App;
use vibe_engine::input::ActionBindings;
use vibe_engine::prelude::*;

/// An `InputActions` with one action that the engine does not have.
fn of_the_game() -> InputActions {
    let mut actions = InputActions::new();
    actions.add_action("Pause", ActionBindings::new().with_key(KeyCode::Escape));
    actions
}

fn has_pause(app: &App) -> bool {
    let actions = app.world().resource::<InputActions>();
    actions.get_bindings("Pause").is_some()
}

/// Runs three frames, and checks that the action of the game is there before and after.
fn kept_through_frames(mut app: App) {
    assert!(has_pause(&app));
    for _ in 0..3 {
        app.update();
    }
    assert!(has_pause(&app));
}

/// `Game::resource` inserts before `InputPlugin` is added, in `Game::into_app`; the app can
/// insert after it. Either one stays for the frames after.
#[test]
fn req_input_006_the_input_actions_of_a_game_is_kept() {
    kept_through_frames(Game::new().resource(of_the_game()).into_app());

    let mut after = Game::new().into_app();
    after.insert_resource(of_the_game());
    kept_through_frames(after);
}
