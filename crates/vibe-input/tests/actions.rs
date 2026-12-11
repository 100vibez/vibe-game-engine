//! `InputPlugin` gives an app an empty `InputActions` resource, which systems add actions
//! to and which a resource of the game replaces (REQ-INPUT-006).

use vibe_core::ecs::{Res, ResMut, SystemOrder};
use vibe_core::{resource, App, KeyCode, WindowReport};
use vibe_input::{
    ActionBindings, InputActions, InputBinding, InputPlugin, Keyboard, Mouse, Touches,
};

/// The names of the actions of the examples of the crate.
const NAMES: [&str; 4] = ["Jump", "Fire", "Move", "Pause"];

/// What a system saw of the action "Jump" in each frame: whether it was there, and whether
/// it was pressed.
#[derive(Default)]
struct Seen(Vec<(bool, bool)>);
resource!(Seen);

/// Adds "Jump" in the first frame in which it is not there.
fn add_jump(mut actions: ResMut<InputActions>) {
    if actions.get_bindings("Jump").is_none() {
        actions.add_action("Jump", ActionBindings::new().with_key(KeyCode::Space));
    }
}

fn see_jump(
    actions: Res<InputActions>,
    keyboard: Res<Keyboard>,
    mouse: Res<Mouse>,
    touches: Res<Touches>,
    mut seen: ResMut<Seen>,
) {
    let there = actions.get_bindings("Jump").is_some();
    let pressed = actions.pressed("Jump", &keyboard, &mouse, &touches);
    seen.0.push((there, pressed));
}

fn jump_bindings(app: &App) -> Option<Vec<InputBinding>> {
    let actions = app.world().resource::<InputActions>();
    actions
        .get_bindings("Jump")
        .map(|bindings| bindings.bindings().to_vec())
}

/// An `InputActions` of the game, with one action that the engine does not have.
fn of_the_game() -> InputActions {
    let mut actions = InputActions::new();
    actions.add_action("Pause", ActionBindings::new().with_key(KeyCode::Escape));
    actions
}

fn has_pause(app: &App) -> bool {
    let actions = app.world().resource::<InputActions>();
    actions.get_bindings("Pause").is_some()
}

/// Criterion 1. `InputActions` has no way to count or list its actions, so the test asks
/// for the names that the examples use.
#[test]
fn req_input_006_the_plugin_adds_input_actions_without_actions() {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.update();

    let actions = app.world().resource::<InputActions>();
    for name in NAMES {
        assert!(actions.get_bindings(name).is_none(), "{name} is there");
    }
}

/// Criteria 2 and 3: a system adds an action in the first frame, and it is there in every
/// frame after, and works.
#[test]
fn req_input_006_an_action_that_a_system_adds_stays_for_the_next_frames() {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.insert_resource(Seen::default());
    app.add_system(add_jump);
    app.add_system(see_jump.after(add_jump));

    app.update();
    assert_eq!(
        jump_bindings(&app),
        Some(vec![InputBinding::Key(KeyCode::Space)])
    );

    app.update();
    let space = WindowReport::Key {
        key: KeyCode::Space,
        pressed: true,
    };
    app.world_mut().send_event(space);
    app.update();
    app.update();

    assert_eq!(
        jump_bindings(&app),
        Some(vec![InputBinding::Key(KeyCode::Space)])
    );
    let seen = &app.world().resource::<Seen>().0;
    assert_eq!(
        seen,
        &[(true, false), (true, false), (true, true), (true, true)]
    );
}

/// Criterion 4: an `InputActions` that the game inserts before the plugin is kept by the
/// plugin, and one inserted after replaces the empty one. Neither is replaced in the frames
/// after.
#[test]
fn req_input_006_an_input_actions_of_the_game_is_kept() {
    let mut before = App::new();
    before.insert_resource(of_the_game());
    before.add_plugin(InputPlugin);

    let mut after = App::new();
    after.add_plugin(InputPlugin);
    after.insert_resource(of_the_game());

    for app in [&mut before, &mut after] {
        assert!(has_pause(app));
        for _ in 0..3 {
            app.update();
        }
        assert!(has_pause(app));
    }
}
