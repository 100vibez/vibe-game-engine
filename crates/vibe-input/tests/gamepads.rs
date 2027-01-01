//! The state of the gamepads in an app without a window (REQ-INPUT-021, REQ-INPUT-022), from
//! the reports that a window would hand over.

use vibe_core::{App, GamepadAxis, GamepadButton, GamepadChange, InputGate, WindowReport};
use vibe_input::{
    DeadZone, Gamepad, GamepadLayout, Gamepads, InputPlugin, InputRecorder, StepsWait, Stick,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app
}

/// A frame in which the gamepad `pad` reports `changes`.
fn frame(app: &mut App, pad: u32, changes: &[GamepadChange]) {
    for &change in changes {
        app.world_mut()
            .send_event(WindowReport::Gamepad { pad, change });
    }
    app.update();
}

fn button(button: GamepadButton, pressed: bool) -> GamepadChange {
    GamepadChange::Button { button, pressed }
}

fn axis(axis: GamepadAxis, value: f32) -> GamepadChange {
    GamepadChange::Axis { axis, value }
}

fn pads(app: &App) -> &Gamepads {
    app.world().resource::<Gamepads>()
}

fn pad(app: &App, id: u32) -> &Gamepad {
    pads(app).get(id).expect("the gamepad is connected")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn req_input_021_a_gamepad_is_there_from_its_connection_to_its_removal() {
    let mut app = app();
    app.update();
    assert!(pads(&app).is_empty() && pads(&app).in_hand().is_none());

    frame(&mut app, 3, &[GamepadChange::Connected]);
    assert_eq!(pads(&app).in_hand().map(Gamepad::id), Some(3));
    let held = [
        button(GamepadButton::South, true),
        axis(GamepadAxis::RightTrigger, 1.0),
    ];
    frame(&mut app, 3, &held);
    frame(&mut app, 3, &[GamepadChange::Connected]);
    assert!(pad(&app, 3).pressed(GamepadButton::South), "said again");

    frame(&mut app, 3, &[GamepadChange::Removed]);
    assert!(pads(&app).is_empty() && pads(&app).in_hand().is_none());
}

#[test]
fn req_input_021_a_button_is_just_pressed_and_just_released_for_one_frame() {
    let mut app = app();
    let start = GamepadButton::Start;
    let now = |app: &App| {
        let pad = pad(app, 0);
        [
            pad.pressed(start),
            pad.just_pressed(start),
            pad.just_released(start),
        ]
    };
    frame(&mut app, 0, &[button(start, true)]);
    assert_eq!(now(&app), [true, true, false]);
    frame(&mut app, 0, &[]);
    assert_eq!(now(&app), [true, false, false]);
    frame(&mut app, 0, &[button(start, false)]);
    assert_eq!(now(&app), [false, false, true]);
    frame(&mut app, 0, &[button(start, true), button(start, false)]);
    assert_eq!(now(&app), [false, true, true], "a tap within a frame");
}

#[test]
fn req_input_021_the_gamepad_that_was_used_last_is_the_one_in_hand() {
    let mut app = app();
    frame(&mut app, 0, &[GamepadChange::Connected]);
    frame(&mut app, 1, &[GamepadChange::Connected]);
    let in_hand = |app: &App| pads(app).in_hand().map(Gamepad::id);
    assert_eq!(in_hand(&app), Some(0));

    frame(&mut app, 1, &[axis(GamepadAxis::LeftStickX, 0.1)]);
    assert_eq!(in_hand(&app), Some(0), "a stick that nobody touches");
    frame(&mut app, 1, &[axis(GamepadAxis::LeftStickX, 0.9)]);
    assert_eq!(in_hand(&app), Some(1));
    frame(&mut app, 0, &[axis(GamepadAxis::RightStickY, -0.02)]);
    assert_eq!(in_hand(&app), Some(1));
    frame(&mut app, 1, &[GamepadChange::Removed]);
    assert_eq!(in_hand(&app), Some(0));
}

#[test]
fn req_input_021_a_gamepad_is_not_used_by_what_was_held_before() {
    let mut app = app();
    let in_hand = |app: &App| pads(app).in_hand().map(Gamepad::id);
    let idle = axis(GamepadAxis::LeftStickX, 0.01);
    let held = [
        button(GamepadButton::South, true),
        axis(GamepadAxis::RightTrigger, 0.6),
    ];
    frame(&mut app, 0, &held);
    frame(&mut app, 1, &[button(GamepadButton::East, true)]);
    assert_eq!(in_hand(&app), Some(1));

    let again = [GamepadChange::Connected, held[0], held[1], idle];
    for change in again {
        frame(&mut app, 0, &[change]);
        assert_eq!(in_hand(&app), Some(1), "{change:?} is nothing new");
    }
    frame(&mut app, 0, &[button(GamepadButton::South, false)]);
    assert_eq!(in_hand(&app), Some(1), "let go");
    frame(&mut app, 0, &[axis(GamepadAxis::RightTrigger, 0.8)]);
    assert_eq!(in_hand(&app), Some(0), "pulled farther");
}

#[test]
fn req_input_021_a_gamepad_that_comes_back_is_not_in_hand_until_it_is_used() {
    let mut app = app();
    frame(&mut app, 0, &[GamepadChange::Connected]);
    let used = [
        button(GamepadButton::East, true),
        button(GamepadButton::East, false),
    ];
    frame(&mut app, 1, &used);
    assert_eq!(pads(&app).in_hand().map(Gamepad::id), Some(1));
    frame(&mut app, 1, &[GamepadChange::Removed]);
    frame(&mut app, 1, &[GamepadChange::Connected]);
    assert_eq!(pads(&app).in_hand().map(Gamepad::id), Some(0));
}

#[test]
fn req_input_021_the_focus_said_again_releases_nothing() {
    let mut app = app();
    let held = [
        button(GamepadButton::South, true),
        axis(GamepadAxis::RightTrigger, 1.0),
    ];
    frame(&mut app, 0, &held);
    InputGate::default().admit(app.world_mut(), WindowReport::Focused(true));
    app.update();
    let pad = pad(&app, 0);
    assert!(pad.pressed(GamepadButton::South) && !pad.just_released(GamepadButton::South));
    assert_eq!(pad.right_trigger(), 1.0);
}

/// While none was used, one that is held is taken before one that nobody touches.
#[test]
fn req_input_021_a_gamepad_that_is_held_is_taken_while_none_was_used() {
    let mut app = app();
    let stands = |value| GamepadChange::Stands {
        axis: GamepadAxis::RightTrigger,
        value,
    };
    let in_hand = |app: &App| {
        let pads = app.world().resource::<Gamepads>();
        pads.in_hand().map(Gamepad::id)
    };
    frame(&mut app, 0, &[GamepadChange::Connected]);
    frame(&mut app, 1, &[stands(0.75)]);
    frame(&mut app, 2, &[stands(0.75)]);
    assert_eq!(in_hand(&app), Some(1));
    frame(&mut app, 1, &[GamepadChange::Removed]);
    assert_eq!(in_hand(&app), Some(2));
    frame(&mut app, 2, &[stands(0.0)]);
    assert_eq!(in_hand(&app), Some(0), "nobody holds one");

    frame(&mut app, 0, &[button(GamepadButton::South, true)]);
    frame(&mut app, 2, &[stands(0.75)]);
    assert_eq!(in_hand(&app), Some(0), "it was used");
}

#[test]
fn req_input_021_a_gamepad_that_is_taken_reads_as_let_go_until_the_next_frame() {
    let mut app = app();
    let held = [
        button(GamepadButton::South, true),
        axis(GamepadAxis::LeftStickX, 1.0),
        axis(GamepadAxis::RightTrigger, 1.0),
    ];
    frame(&mut app, 0, &held);
    app.world_mut().resource_mut::<Gamepads>().take_all();
    let taken = pad(&app, 0);
    assert!(!taken.pressed(GamepadButton::South) && !taken.just_pressed(GamepadButton::South));
    assert_eq!(taken.down().count(), 0);
    assert_eq!(
        (taken.stick(Stick::Left).0, taken.right_trigger()),
        (0.0, 0.0)
    );

    frame(&mut app, 0, &[]);
    let back = pad(&app, 0);
    assert!(back.pressed(GamepadButton::South) && !back.just_pressed(GamepadButton::South));
    assert_eq!(
        (back.stick(Stick::Left).0, back.right_trigger()),
        (1.0, 1.0)
    );
}

#[test]
fn req_input_022_a_stick_grows_from_the_end_of_its_dead_zone_to_one() {
    let mut app = app();
    let mut at = |x: f32, y: f32| {
        let to = [
            axis(GamepadAxis::LeftStickX, x),
            axis(GamepadAxis::LeftStickY, y),
        ];
        frame(&mut app, 0, &to);
        pad(&app, 0).stick(Stick::Left)
    };
    assert_eq!(at(0.15, 0.0), (0.0, 0.0));
    assert_eq!(at(-0.1, 0.1), (0.0, 0.0), "the dead zone is round");
    let (x, y) = at(0.12, 0.12);
    let counts = (0.12_f32.hypot(0.12) - 0.15) / 0.85;
    assert!(near(x.hypot(y), counts) && near(x, y), "round: ({x}, {y})");
    let (x, _) = at(0.151, 0.0);
    assert!(x > 0.0 && x < 0.002, "no step at the end: {x}");
    assert!(near(at(0.575, 0.0).0, 0.5));
    assert_eq!(at(-1.0, 0.0), (-1.0, 0.0));
    let (x, y) = at(1.0, 1.0);
    assert!(near(x.hypot(y), 1.0) && near(x, y), "({x}, {y})");
}

#[test]
fn req_input_022_a_trigger_grows_from_the_end_of_its_dead_zone_to_one() {
    let mut app = app();
    let mut at = |value: f32| {
        let to = [
            axis(GamepadAxis::LeftTrigger, value),
            axis(GamepadAxis::RightTrigger, value),
        ];
        frame(&mut app, 0, &to);
        let pad = pad(&app, 0);
        assert_eq!(pad.left_trigger(), pad.right_trigger());
        pad.right_trigger()
    };
    assert_eq!([at(0.0), at(0.05), at(1.0)], [0.0, 0.0, 1.0]);
    assert!(near(at(0.525), 0.5));
    assert_eq!(at(-1.0), 0.0);
}

#[test]
fn req_input_022_the_game_sets_the_dead_zone_also_for_what_is_connected() {
    let mut app = app();
    let full = [
        axis(GamepadAxis::LeftStickX, 0.3),
        axis(GamepadAxis::LeftTrigger, 0.3),
    ];
    frame(&mut app, 0, &full);
    let mut set = |stick, trigger| {
        let mut pads = app.world_mut().resource_mut::<Gamepads>();
        pads.set_dead_zone(DeadZone { stick, trigger });
        frame(&mut app, 1, &full);
        [0, 1].map(|id| {
            let pad = pad(&app, id);
            (pad.stick(Stick::Left).0, pad.left_trigger())
        })
    };
    assert_eq!(set(0.0, 0.0), [(0.3, 0.3); 2]);
    assert_eq!(set(0.4, 0.4), [(0.0, 0.0); 2]);
    assert_eq!(set(1.0, 2.0), [(0.0, 0.0); 2], "nothing counts any more");
    assert_eq!(pad(&app, 0).raw(GamepadAxis::LeftStickX), 0.3);
}

#[test]
fn req_input_022_a_value_that_is_no_number_changes_nothing() {
    let mut app = app();
    frame(&mut app, 0, &[axis(GamepadAxis::LeftStickX, 0.8)]);
    let bad = [f32::NAN, f32::INFINITY].map(|value| axis(GamepadAxis::LeftStickX, value));
    frame(&mut app, 0, &bad);
    assert_eq!(pad(&app, 0).raw(GamepadAxis::LeftStickX), 0.8);
    frame(&mut app, 72, &bad);
    assert!(pads(&app).get(72).is_none(), "nor is it a gamepad");
}

#[test]
fn req_input_022_a_dead_zone_that_is_none_does_not_move_a_gamepad() {
    for wrong in [f32::NAN, f32::NEG_INFINITY, f32::INFINITY, -0.5] {
        let mut app = app();
        let mut pads = app.world_mut().resource_mut::<Gamepads>();
        pads.set_dead_zone(DeadZone {
            stick: wrong,
            trigger: wrong,
        });
        let dead = pads.dead_zone();
        for part in [dead.stick, dead.trigger] {
            assert!((0.0..=1.0).contains(&part), "{wrong} became {part}");
        }
        frame(&mut app, 0, &[GamepadChange::Connected]);
        let pad = pad(&app, 0);
        assert_eq!(pad.stick(Stick::Left), (0.0, 0.0), "{wrong}");
        assert_eq!([pad.left_trigger(), pad.right_trigger()], [0.0; 2]);
    }
}

#[test]
fn req_input_021_the_window_without_the_focus_lets_go_of_everything() {
    let mut app = app();
    let held = [
        button(GamepadButton::East, true),
        axis(GamepadAxis::LeftStickX, 1.0),
        axis(GamepadAxis::RightTrigger, 1.0),
    ];
    frame(&mut app, 0, &held);
    InputGate::default().admit(app.world_mut(), WindowReport::Focused(false));
    app.update();

    let pad = pad(&app, 0);
    assert!(!pad.pressed(GamepadButton::East) && pad.just_released(GamepadButton::East));
    assert_eq!((pad.stick(Stick::Left).0, pad.right_trigger()), (0.0, 0.0));
}

#[test]
fn req_input_023_the_game_puts_buttons_and_sticks_right_that_are_reported_wrongly() {
    let mut app = app();
    let (south, east) = (GamepadButton::South, GamepadButton::East);
    let up = GamepadAxis::LeftStickY;
    frame(&mut app, 0, &[button(south, true), axis(up, -1.0)]);

    let layout = GamepadLayout {
        buttons: vec![(south, east), (east, south)],
        turned: vec![up, GamepadAxis::RightTrigger],
    };
    let mut pads = app.world_mut().resource_mut::<Gamepads>();
    pads.set_layout(layout.clone());
    assert_eq!(pads.layout(), &layout);
    assert!(!pad(&app, 0).pressed(south), "held under another name");

    let changes = [
        button(south, true),
        axis(up, -1.0),
        axis(GamepadAxis::LeftStickX, 0.5),
        axis(GamepadAxis::RightTrigger, 1.0),
    ];
    frame(&mut app, 0, &changes);
    let pad = pad(&app, 0);
    assert!(pad.pressed(east) && !pad.pressed(south));
    assert_eq!(pad.raw(up), 1.0, "turned round");
    assert_eq!(pad.raw(GamepadAxis::LeftStickX), 0.5, "left alone");
    assert_eq!(pad.right_trigger(), 1.0, "a trigger has one direction");
}

/// Two buttons of the device can count as one of the game.
#[test]
fn req_input_023_a_button_is_down_while_one_of_those_that_count_as_it_is() {
    let mut app = app();
    let (south, east) = (GamepadButton::South, GamepadButton::East);
    let layout = GamepadLayout {
        buttons: vec![(south, east)],
        ..GamepadLayout::default()
    };
    app.world_mut()
        .resource_mut::<Gamepads>()
        .set_layout(layout);
    frame(&mut app, 0, &[button(south, true)]);
    frame(&mut app, 0, &[button(east, true)]);
    assert!(!pad(&app, 0).just_pressed(east), "it was down already");
    frame(&mut app, 0, &[button(east, false)]);
    let now = pad(&app, 0);
    assert!(
        now.pressed(east) && !now.just_released(east),
        "south holds it"
    );
    frame(&mut app, 0, &[button(south, false)]);
    let now = pad(&app, 0);
    assert!(!now.pressed(east) && now.just_released(east));
}

#[test]
fn req_input_023_without_corrections_every_stick_reads_as_the_device_gives_it() {
    let mut app = app();
    let values = [-0.9, 0.8, 0.7, -0.6, 0.5, 0.4];
    let all: Vec<_> = GamepadAxis::ALL.into_iter().zip(values).collect();
    let changes: Vec<_> = all.iter().map(|&(name, value)| axis(name, value)).collect();
    frame(&mut app, 0, &changes);
    for (name, value) in all {
        assert_eq!(pad(&app, 0).raw(name), value, "{name:?}");
    }
}

#[test]
fn req_input_023_a_layout_that_is_written_reads_back_the_same() {
    let layout = GamepadLayout {
        buttons: vec![(GamepadButton::South, GamepadButton::East)],
        turned: vec![GamepadAxis::RightStickY],
    };
    let text = serde_json::to_string(&layout).expect("a text");
    let read: GamepadLayout = serde_json::from_str(&text).expect("a layout");
    assert_eq!(read, layout, "{text}");
}

#[test]
fn req_input_023_a_layout_is_read_from_the_settings_of_a_player() {
    let text = r#"{"buttons": [["South", "East"]]}"#;
    let layout: GamepadLayout = serde_json::from_str(text).expect("a layout");
    assert_eq!(
        layout.buttons,
        [(GamepadButton::South, GamepadButton::East)]
    );
    assert!(layout.turned.is_empty());
}

/// A gamepad that nothing was heard of yet, with a stick that gives no number: as the window hands
/// it over, and as a test sends it.
#[test]
fn req_input_022_a_value_that_is_no_number_makes_no_gamepad_known() {
    let (stick, trigger) = (GamepadAxis::LeftStickX, GamepadAxis::RightTrigger);
    let stands = |value| GamepadChange::Stands {
        axis: trigger,
        value,
    };
    let wrong = [
        axis(stick, f32::NAN),
        axis(trigger, f32::INFINITY),
        stands(f32::NAN),
        stands(f32::NEG_INFINITY),
    ];
    let borders: [fn(&mut App); 4] = [
        |_| {},
        |app| app.world_mut().resource_mut::<InputRecorder>().start(),
        |app| {
            app.update();
            app.world_mut().resource_mut::<InputRecorder>().start();
        },
        |app| {
            app.insert_resource(StepsWait);
        },
    ];
    for change in wrong {
        for (place, border) in borders.iter().enumerate() {
            let ways: [fn(&mut App, GamepadChange); 2] = [
                |app, change| {
                    let report = WindowReport::Gamepad { pad: 7, change };
                    InputGate::default().admit(app.world_mut(), report);
                },
                |app, change| {
                    let report = WindowReport::Gamepad { pad: 7, change };
                    app.world_mut().send_event(report);
                },
            ];
            for (way, say) in ways.iter().enumerate() {
                let mut app = app();
                app.update();
                say(&mut app, change);
                border(&mut app);
                app.update();
                app.world_mut().remove_resource::<StepsWait>();
                app.update();
                assert!(pads(&app).is_empty(), "{change:?}, {place}, {way}");
            }
        }
    }
}
