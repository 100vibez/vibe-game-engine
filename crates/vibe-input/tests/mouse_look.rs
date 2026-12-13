//! What a first-person game reads in a frame: the value of its actions from what the window
//! reported (REQ-INPUT-009, REQ-INPUT-010), and whether the cursor is grabbed
//! (REQ-INPUT-011). An app without a window, as in `systems.rs`.

use vibe_core::ecs::{Res, ResMut, SystemOrder};
use vibe_core::{resource, App, CursorGrab, KeyCode, WindowReport};
use vibe_input::{ActionBindings, InputActions, InputPlugin, Keyboard, Mouse, Touches};

/// What the game saw in each frame: the value of "Move" and of "Look", and whether the
/// cursor was grabbed.
#[derive(Default)]
struct Seen(Vec<((f32, f32), (f32, f32), bool)>);
resource!(Seen);

/// Whether the game asks for the cursor in the next frame, as after a click into the window.
#[derive(Default)]
struct AskForCursor(bool);
resource!(AskForCursor);

fn bind(mut actions: ResMut<InputActions>, mut cursor: ResMut<CursorGrab>) {
    actions.add_action(
        "Move",
        ActionBindings::new().with_vector(KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D),
    );
    actions.add_action("Look", ActionBindings::new().with_mouse_motion(0.01));
    cursor.set_release_key(Some(KeyCode::Escape));
}

fn ask(mut ask: ResMut<AskForCursor>, mut cursor: ResMut<CursorGrab>) {
    if std::mem::take(&mut ask.0) {
        cursor.grab();
    }
}

fn see(
    actions: Res<InputActions>,
    keyboard: Res<Keyboard>,
    mouse: Res<Mouse>,
    touches: Res<Touches>,
    cursor: Res<CursorGrab>,
    mut seen: ResMut<Seen>,
) {
    let movement = actions.vector("Move", &keyboard, &mouse, &touches);
    let look = actions.vector("Look", &keyboard, &mouse, &touches);
    seen.0.push((movement, look, cursor.is_grabbed()));
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.insert_resource(Seen::default());
    app.insert_resource(AskForCursor::default());
    app.add_startup_system(bind);
    app.add_system(ask);
    app.add_system(see.after(ask));
    app
}

fn frame(app: &mut App, reports: &[WindowReport]) -> ((f32, f32), (f32, f32), bool) {
    for &report in reports {
        app.world_mut().send_event(report);
    }
    app.update();
    *app.world().resource::<Seen>().0.last().expect("a frame")
}

fn key(key: KeyCode, pressed: bool) -> WindowReport {
    WindowReport::Key { key, pressed }
}

#[test]
fn req_input_009_a_system_reads_the_value_of_the_keys_of_its_frame() {
    let mut app = app();
    assert_eq!(frame(&mut app, &[]).0, (0.0, 0.0));
    assert_eq!(frame(&mut app, &[key(KeyCode::W, true)]).0, (0.0, 1.0));

    let (x, y) = frame(&mut app, &[key(KeyCode::A, true)]).0;
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!(
        (x + half).abs() < 1e-6 && (y - half).abs() < 1e-6,
        "({x}, {y})"
    );

    // Held keys keep their value in the frames after.
    assert_eq!(frame(&mut app, &[key(KeyCode::W, false)]).0, (-1.0, 0.0));
    assert_eq!(frame(&mut app, &[]).0, (-1.0, 0.0));
}

#[test]
fn req_input_010_a_system_reads_the_motion_of_the_mouse_of_its_frame() {
    let mut app = app();
    let motion = [
        WindowReport::RawMotion { x: 30.0, y: 10.0 },
        WindowReport::RawMotion { x: 20.0, y: -40.0 },
        // The cursor is held in place; its position does not count.
        WindowReport::PointerMoved { x: 400.0, y: 300.0 },
    ];
    let (_, look, _) = frame(&mut app, &motion);
    assert!(
        (look.0 - 0.5).abs() < 1e-6 && (look.1 - 0.3).abs() < 1e-6,
        "{look:?}"
    );
    assert_eq!(
        frame(&mut app, &[]).1,
        (0.0, 0.0),
        "no motion in this frame"
    );
}

#[test]
fn req_input_011_the_cursor_is_given_back_with_the_focus_and_the_release_key() {
    let mut app = app();
    let grabbed = |app: &mut App, reports: &[WindowReport]| frame(app, reports).2;
    let ask = |app: &mut App| app.world_mut().resource_mut::<AskForCursor>().0 = true;

    assert!(!grabbed(&mut app, &[]));
    ask(&mut app);
    assert!(grabbed(&mut app, &[]));
    assert!(
        grabbed(&mut app, &[]),
        "it stays until something gives it back"
    );

    // The window loses the focus.
    assert!(!grabbed(&mut app, &[WindowReport::Focused(false)]));
    ask(&mut app);
    assert!(!grabbed(&mut app, &[]), "not without the focus");
    assert!(!grabbed(&mut app, &[WindowReport::Focused(true)]));
    ask(&mut app);
    assert!(grabbed(&mut app, &[]));

    // The release key that the game set.
    assert!(grabbed(&mut app, &[key(KeyCode::Space, true)]));
    assert!(!grabbed(&mut app, &[key(KeyCode::Escape, true)]));
    assert!(app
        .world()
        .resource::<Keyboard>()
        .just_pressed(KeyCode::Escape));
}
