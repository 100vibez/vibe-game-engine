//! The input state is written by systems from what the window reported (REQ-CORE-013).

use vibe_core::ecs::{Res, ResMut};
use vibe_core::{resource, App, KeyCode, MouseButton, Phase, TouchPhase, WindowReport};
use vibe_input::{InputActions, InputPlugin, Keyboard, Mouse, Touches};

/// What a system of each of two phases saw of the Space key: down, pressed in this frame,
/// released in this frame.
#[derive(Default)]
struct Seen {
    update: Vec<(bool, bool, bool)>,
    draw: Vec<(bool, bool, bool)>,
}
resource!(Seen);

fn space(keyboard: &Keyboard) -> (bool, bool, bool) {
    (
        keyboard.pressed(KeyCode::Space),
        keyboard.just_pressed(KeyCode::Space),
        keyboard.just_released(KeyCode::Space),
    )
}

fn see_in_update(keyboard: Res<Keyboard>, mut seen: ResMut<Seen>) {
    seen.update.push(space(&keyboard));
}

fn see_in_draw(keyboard: Res<Keyboard>, mut seen: ResMut<Seen>) {
    seen.draw.push(space(&keyboard));
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.insert_resource(Seen::default());
    app.add_system(see_in_update);
    app.add_system_in(Phase::Draw, see_in_draw);
    app
}

/// Does what the window loop does between two frames.
fn report(app: &mut App, report: WindowReport) {
    app.world_mut().send_event(report);
}

fn key(pressed: bool) -> WindowReport {
    WindowReport::Key {
        key: KeyCode::Space,
        pressed,
    }
}

#[test]
fn req_core_013_the_plugin_adds_the_input_resources() {
    let app = app();

    let world = app.world();
    assert!(world.contains_resource::<Keyboard>());
    assert!(world.contains_resource::<Mouse>());
    assert!(world.contains_resource::<Touches>());
    assert!(world.contains_resource::<InputActions>());
}

#[test]
fn req_core_013_a_key_that_the_window_reported_is_seen_by_the_systems_of_the_frame() {
    let mut app = app();

    app.update();
    report(&mut app, key(true));
    app.update();
    app.update();
    report(&mut app, key(false));
    app.update();
    app.update();

    let seen = app.world().resource::<Seen>();
    assert_eq!(
        seen.update,
        [
            (false, false, false),
            // Pressed in this frame.
            (true, true, false),
            // Held: what holds for one frame only was cleared.
            (true, false, false),
            (false, false, true),
            (false, false, false),
        ]
    );
    // Every phase of a frame sees the same state.
    assert_eq!(seen.draw, seen.update);
}

#[test]
fn req_core_013_the_mouse_is_written_from_reports_and_its_frame_values_are_cleared() {
    let mut app = app();
    report(&mut app, WindowReport::PointerMoved { x: 10.0, y: 20.0 });
    app.update();

    report(&mut app, WindowReport::PointerMoved { x: 13.0, y: 24.0 });
    report(
        &mut app,
        WindowReport::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        },
    );
    report(
        &mut app,
        WindowReport::Scrolled {
            x: 0.0,
            y: 2.0,
            unit: vibe_core::ScrollUnit::Lines,
            phase: vibe_core::TouchPhase::Moved,
        },
    );
    app.update();

    let mouse = app.world().resource::<Mouse>();
    assert_eq!(mouse.position(), (13.0, 24.0));
    assert_eq!(mouse.delta(), (3.0, 4.0));
    assert_eq!(mouse.scroll(), (0.0, 2.0));
    assert!(mouse.pressed(MouseButton::Left));
    assert!(mouse.just_pressed(MouseButton::Left));

    app.update();

    let mouse = app.world().resource::<Mouse>();
    assert_eq!(mouse.position(), (13.0, 24.0));
    assert_eq!(mouse.delta(), (0.0, 0.0));
    assert_eq!(mouse.scroll(), (0.0, 0.0));
    assert!(mouse.pressed(MouseButton::Left));
    assert!(!mouse.just_pressed(MouseButton::Left));
}

#[test]
fn req_core_013_touches_are_written_from_reports() {
    let touch = |phase| WindowReport::Touch {
        id: 7,
        x: 5.0,
        y: 6.0,
        phase,
    };
    let mut app = app();

    report(&mut app, touch(TouchPhase::Started));
    app.update();
    let touches = app.world().resource::<Touches>();
    assert!(touches.is_touching());
    assert_eq!(touches.just_started().len(), 1);
    assert_eq!(touches.get(7).map(|touch| touch.position), Some((5.0, 6.0)));

    app.update();
    let touches = app.world().resource::<Touches>();
    assert!(touches.is_touching());
    assert!(touches.just_started().is_empty());

    report(&mut app, touch(TouchPhase::Ended));
    app.update();
    let touches = app.world().resource::<Touches>();
    assert!(!touches.is_touching());
    assert_eq!(touches.just_ended().len(), 1);
}

#[test]
fn req_core_013_reports_of_other_kinds_change_no_input_state() {
    let mut app = app();

    report(&mut app, WindowReport::Focused(true));
    report(
        &mut app,
        WindowReport::Resized {
            width: 3,
            height: 4,
        },
    );
    app.update();

    assert_eq!(
        app.world().resource::<Seen>().update,
        [(false, false, false)]
    );
    assert_eq!(app.world().resource::<Mouse>().position(), (0.0, 0.0));
    assert!(!app.world().resource::<Touches>().is_touching());
}

/// REQ-INPUT-002: the cursor leaves the window at one edge and comes back at another.
#[test]
fn req_input_002_the_first_motion_after_the_cursor_re_enters_gives_no_delta() {
    let mut app = app();
    report(&mut app, WindowReport::PointerMoved { x: 10.0, y: 20.0 });
    app.update();

    report(&mut app, WindowReport::PointerMoved { x: 12.0, y: 20.0 });
    report(&mut app, WindowReport::PointerLeft);
    report(&mut app, WindowReport::PointerEntered);
    report(&mut app, WindowReport::PointerMoved { x: 500.0, y: 9.0 });
    report(&mut app, WindowReport::PointerMoved { x: 503.0, y: 9.0 });
    app.update();

    // What moved before and after counts, the way outside the window does not.
    let mouse = app.world().resource::<Mouse>();
    assert_eq!(mouse.position(), (503.0, 9.0));
    assert_eq!(mouse.delta(), (5.0, 0.0));
}

/// REQ-INPUT-003: the window reports a cursor that stays at the edge, frame after frame,
/// while the device reports motion to the right.
#[test]
fn req_input_003_raw_motion_goes_on_while_the_cursor_stays_in_place() {
    let mut app = app();
    let at_the_edge = WindowReport::PointerMoved { x: 799.0, y: 300.0 };
    report(&mut app, at_the_edge);
    app.update();

    for _ in 0..5 {
        report(&mut app, at_the_edge);
        report(&mut app, WindowReport::RawMotion { x: 3.0, y: 0.0 });
        report(&mut app, WindowReport::RawMotion { x: 4.0, y: -1.0 });
        app.update();

        let mouse = app.world().resource::<Mouse>();
        assert_eq!(mouse.raw_delta(), (7.0, -1.0));
        assert_eq!(mouse.delta(), (0.0, 0.0));
        assert_eq!(mouse.position(), (799.0, 300.0));
    }

    // A frame without motion.
    app.update();
    let mouse = app.world().resource::<Mouse>();
    assert_eq!(mouse.raw_delta(), (0.0, 0.0));
}

/// An app in which the Space key, the left mouse button and one finger have been down for a
/// frame.
fn app_with_all_held() -> App {
    let mut app = app();
    report(&mut app, key(true));
    report(
        &mut app,
        WindowReport::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        },
    );
    report(
        &mut app,
        WindowReport::Touch {
            id: 7,
            x: 5.0,
            y: 6.0,
            phase: TouchPhase::Started,
        },
    );
    app.update();
    app.update();
    app
}

#[test]
fn req_input_004_losing_the_focus_releases_what_is_held() {
    let mut app = app_with_all_held();

    report(&mut app, WindowReport::Focused(false));
    app.update();

    let world = app.world();
    assert_eq!(space(world.resource::<Keyboard>()), (false, false, true));
    let mouse = world.resource::<Mouse>();
    assert!(!mouse.pressed(MouseButton::Left));
    assert!(mouse.just_released(MouseButton::Left));
    let touches = world.resource::<Touches>();
    assert!(!touches.is_touching());
    assert_eq!(touches.just_ended().len(), 1);

    // Released in that frame only.
    app.update();
    let world = app.world();
    assert_eq!(space(world.resource::<Keyboard>()), (false, false, false));
    assert!(!world.resource::<Mouse>().just_released(MouseButton::Left));
    assert!(world.resource::<Touches>().just_ended().is_empty());
}

#[test]
fn req_input_004_a_key_is_down_again_only_after_a_new_press() {
    let mut app = app_with_all_held();
    report(&mut app, WindowReport::Focused(false));
    app.update();

    report(&mut app, WindowReport::Focused(true));
    app.update();
    let world = app.world();
    assert_eq!(space(world.resource::<Keyboard>()), (false, false, false));
    assert!(!world.resource::<Mouse>().pressed(MouseButton::Left));

    // The key comes up, and goes down again.
    report(&mut app, key(false));
    app.update();
    assert_eq!(
        space(app.world().resource::<Keyboard>()),
        (false, false, false)
    );
    report(&mut app, key(true));
    app.update();
    assert_eq!(
        space(app.world().resource::<Keyboard>()),
        (true, true, false)
    );
}

#[test]
fn req_input_005_a_tap_between_two_frames_is_seen_in_one_frame() {
    let mut app = app();
    report(&mut app, key(true));
    report(&mut app, key(false));
    app.update();
    app.update();

    assert_eq!(
        app.world().resource::<Seen>().update,
        [(false, true, true), (false, false, false)]
    );
}
