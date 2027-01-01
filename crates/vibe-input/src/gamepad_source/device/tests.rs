//! The reader of the gamepads without a device: what is asked of the library and when, what its
//! events become, and what the log says (REQ-INPUT-021).

use std::sync::atomic::Ordering;

use vibe_core::{App, InputGate};

use super::*;
use crate::{InputPlugin, InputRecording, StepsWait};

#[test]
fn req_input_021_every_stick_and_trigger_of_the_engine_has_one_of_the_library() {
    let sticks = STICKS.into_iter().filter_map(stick_of);
    let all: Vec<GamepadAxis> = sticks
        .chain(TRIGGERS.into_iter().filter_map(trigger_of))
        .collect();
    assert_eq!(all, GamepadAxis::ALL);
}

/// The library calls the shoulder buttons triggers, and the triggers second triggers.
#[test]
fn req_input_021_a_shoulder_is_a_button_and_a_trigger_is_not() {
    assert_eq!(
        button_of(Button::RightTrigger),
        Some(GamepadButton::RightShoulder)
    );
    assert_eq!(trigger_of(Button::RightTrigger), None);
    assert_eq!(button_of(Button::RightTrigger2), None);
}

#[test]
fn req_input_021_that_no_gamepad_was_found_is_said_once() {
    let begun = Instant::now();
    let late = begun + SEARCH;
    let mut search = Search::Since(begun);
    assert!(!search.ends_with_none(false, begun), "too early to know");
    assert!(search.ends_with_none(false, late));
    assert!(!search.ends_with_none(false, late + SEARCH), "twice");

    let mut search = Search::Since(begun);
    assert!(!search.ends_with_none(true, begun));
    assert!(!search.ends_with_none(false, late), "one was there");
}

/// A gamepad with the number 0 and a trigger that is held, as the library would know it.
struct Fake {
    is_there: bool,
    changes: Vec<GamepadChange>,
}

fn pad(change: GamepadChange) -> WindowReport {
    WindowReport::Gamepad { pad: 0, change }
}

const HELD: GamepadChange = GamepadChange::Stands {
    axis: GamepadAxis::RightTrigger,
    value: 0.75,
};

impl Device for Fake {
    fn changes(&mut self) -> Vec<WindowReport> {
        self.changes.drain(..).map(pad).collect()
    }

    fn everything(&self) -> Vec<WindowReport> {
        let all = [GamepadChange::Connected, HELD].map(pad);
        all.into_iter().filter(|_| self.is_there).collect()
    }

    fn is_there(&self) -> bool {
        self.is_there
    }
}

/// An app whose reader has `fake` open since `since`.
fn app_with(fake: Fake, since: Instant) -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.world_mut().insert_resource(Reader::Open {
        device: Box::new(Mutex::new(fake)),
        search: Search::Since(since),
    });
    app
}

fn app_with_a_pad() -> App {
    let fake = Fake {
        is_there: true,
        changes: Vec::new(),
    };
    app_with(fake, Instant::now())
}

/// A frame as the window loop makes it. Returns how far the trigger is for the game.
fn frame(app: &mut App) -> Option<f32> {
    frame_through(&mut InputGate::default(), app)
}

fn frame_through(gate: &mut InputGate, app: &mut App) -> Option<f32> {
    for report in poll(app.world_mut()) {
        gate.admit(app.world_mut(), report);
    }
    app.update();
    let pads = app.world().resource::<Gamepads>();
    pads.get(0).map(|pad| pad.raw(GamepadAxis::RightTrigger))
}

#[test]
fn req_input_021_a_gamepad_that_was_there_before_the_game_is_there_in_its_first_frame() {
    let mut app = app_with_a_pad();
    assert_eq!(frame(&mut app), Some(0.75));
    assert!(poll(app.world_mut()).is_empty(), "once is enough");
}

#[test]
fn req_input_021_a_trigger_that_is_held_counts_again_with_the_focus() {
    let mut app = app_with_a_pad();
    let mut gate = InputGate::default();
    assert_eq!(frame_through(&mut gate, &mut app), Some(0.75));
    gate.admit(app.world_mut(), WindowReport::Focused(false));
    for _ in 0..3 {
        // The reader is asked all the same, and what it says of a trigger is held back.
        assert_eq!(frame_through(&mut gate, &mut app), Some(0.0));
    }
    gate.admit(app.world_mut(), WindowReport::Focused(true));
    let back = [0; 2].map(|_| frame_through(&mut gate, &mut app));
    assert_eq!(
        back[1],
        Some(0.75),
        "one frame after the focus at the latest"
    );
}

/// The steps wait while the first picture of a game is prepared.
#[test]
fn req_input_021_a_trigger_that_is_held_counts_by_the_next_step_after_a_wait() {
    let mut app = app_with_a_pad();
    assert_eq!(frame(&mut app), Some(0.75));
    app.insert_resource(StepsWait);
    for _ in 0..3 {
        assert_eq!(frame(&mut app), Some(0.0), "the game gets nothing of it");
    }
    app.world_mut().remove_resource::<StepsWait>();
    let after = [0; 2].map(|_| frame(&mut app));
    assert_eq!(after[1], Some(0.75));
}

/// The trigger of the gamepad 0 is held all the time, and the gamepad 1 was used last.
#[test]
fn req_input_021_a_trigger_that_is_held_takes_no_other_gamepad_out_of_the_hand() {
    let press = |pressed| {
        let button = GamepadButton::East;
        let change = GamepadChange::Button { button, pressed };
        WindowReport::Gamepad { pad: 1, change }
    };
    let in_hand = |app: &App| {
        let pads = app.world().resource::<Gamepads>();
        pads.in_hand().map(crate::Gamepad::id)
    };
    let mut app = app_with_a_pad();
    frame(&mut app);
    assert_eq!(in_hand(&app), Some(0));
    for report in [press(true), press(false)] {
        app.world_mut().send_event(report);
    }
    frame(&mut app);
    assert_eq!(in_hand(&app), Some(1));
    for focused in [false, true] {
        InputGate::default().admit(app.world_mut(), WindowReport::Focused(focused));
        app.update();
    }
    assert_eq!(frame(&mut app), Some(0.75));
    assert_eq!(in_hand(&app), Some(1), "with the focus again");

    app.world_mut().resource_mut::<InputRecorder>().start();
    app.world_mut().send_event(press(true));
    assert_eq!(frame(&mut app), Some(0.75));
    assert_eq!(in_hand(&app), Some(1), "at the start of a recording");
}

#[test]
fn req_input_021_a_recording_starts_and_ends_with_the_gamepads_of_the_machine() {
    let mut app = app_with_a_pad();
    frame(&mut app);
    app.world_mut().resource_mut::<InputRecorder>().start();
    assert_eq!(
        frame(&mut app),
        Some(0.75),
        "the first frame of a recording"
    );
    let recording = app.world_mut().resource_mut::<InputRecorder>().stop();
    assert_eq!(
        recording.reports(0),
        [GamepadChange::Connected, HELD].map(pad)
    );

    let text = r#"{"step_nanos": 16666666, "frame_count": 2, "frames": []}"#;
    let empty = InputRecording::from_json(text).expect("a recording");
    app.world_mut().resource_mut::<InputPlayer>().play(empty);
    let seen = [0; 3].map(|_| frame(&mut app));
    assert_eq!(
        seen,
        [None, None, Some(0.75)],
        "two frames of the recording"
    );
}

#[test]
fn req_input_021_a_program_that_no_window_asks_does_not_try_to_open_a_device() {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.update();
    app.update();
    assert_eq!(OPENED.load(Ordering::SeqCst), 0);
    assert!(matches!(app.world().resource::<Reader>(), Reader::Closed));
}

/// Keeps what the log says, for the thread that says it.
struct Listener;

std::thread_local! {
    static SAID: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl log::Log for Listener {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let line = format!("{} {}", record.level(), record.args());
        SAID.with_borrow_mut(|said| said.push(line));
    }

    fn flush(&self) {}
}

#[test]
fn req_input_021_the_log_says_once_that_no_gamepad_was_found_and_only_when_none_was() {
    log::set_logger(&Listener).expect("the only logger of these tests");
    log::set_max_level(log::LevelFilter::Info);
    let long_ago = Instant::now().checked_sub(SEARCH).expect("a late start");
    let said_with = |is_there, changes| {
        SAID.with_borrow_mut(Vec::clear);
        let mut app = app_with(Fake { is_there, changes }, long_ago);
        for _ in 0..3 {
            poll(app.world_mut());
        }
        let is_it = |line: &&String| line.starts_with("INFO No gamepad was found");
        SAID.with_borrow(|said| said.iter().filter(is_it).count())
    };
    assert_eq!(said_with(false, vec![]), 1);
    assert_eq!(said_with(true, vec![]), 0);
    let came_and_went = vec![GamepadChange::Connected, GamepadChange::Removed];
    assert_eq!(said_with(false, came_and_went), 0, "one was there");
    let went = vec![GamepadChange::Removed];
    assert_eq!(said_with(false, went), 0, "one was there at the opening");
}

#[test]
fn req_input_021_a_gamepad_that_is_there_says_where_its_sticks_and_triggers_stand() {
    let stick = |axis| match axis {
        Axis::LeftStickX => Some(-0.5),
        Axis::RightStickY => Some(0.25),
        _ => None,
    };
    let trigger = |button| (button == Button::RightTrigger2).then_some(0.75);
    let stands = |axis, value| GamepadChange::Stands { axis, value };
    let expected = [
        GamepadChange::Connected,
        stands(GamepadAxis::LeftStickX, -0.5),
        stands(GamepadAxis::RightStickY, 0.25),
        stands(GamepadAxis::RightTrigger, 0.75),
    ];
    let expected = expected.map(|change| WindowReport::Gamepad { pad: 3, change });
    assert_eq!(snapshot(3, stick, trigger), expected);
}

/// The library makes its codes itself, but reads them from a text, a different one on each
/// system.
#[cfg(target_os = "linux")]
#[test]
fn req_input_021_what_a_gamepad_does_reaches_the_engine_with_its_value() {
    let code: gilrs::ev::Code = serde_json::from_str(r#"{"kind": 3, "code": 5}"#).expect("a code");
    let button = |button, pressed| Some(GamepadChange::Button { button, pressed });
    let axis = |axis, value| Some(GamepadChange::Axis { axis, value });
    let cases = [
        (EventType::Connected, Some(GamepadChange::Connected)),
        (EventType::Disconnected, Some(GamepadChange::Removed)),
        (
            EventType::ButtonPressed(Button::South, code),
            button(GamepadButton::South, true),
        ),
        (
            EventType::ButtonReleased(Button::LeftTrigger, code),
            button(GamepadButton::LeftShoulder, false),
        ),
        (
            EventType::AxisChanged(Axis::RightStickY, -0.6, code),
            axis(GamepadAxis::RightStickY, -0.6),
        ),
        (
            EventType::AxisChanged(Axis::LeftStickX, 0.02, code),
            axis(GamepadAxis::LeftStickX, 0.02),
        ),
        (
            EventType::ButtonChanged(Button::RightTrigger2, 0.3, code),
            axis(GamepadAxis::RightTrigger, 0.3),
        ),
        // Its press says nothing that the value does not.
        (EventType::ButtonPressed(Button::RightTrigger2, code), None),
        // On an unknown gamepad this may be a trigger, or a stick.
        (EventType::AxisChanged(Axis::RightZ, 1.0, code), None),
    ];
    for (event, expected) in cases {
        assert_eq!(change_of(event), expected, "{event:?}");
    }
}

/// A library that gives a value that is none, as a change and when it is asked how the sticks
/// stand. Neither makes the gamepad known.
#[test]
fn req_input_022_a_device_says_nothing_with_a_value_that_is_no_number() {
    struct Broken(f32);
    impl Device for Broken {
        fn changes(&mut self) -> Vec<WindowReport> {
            let (axis, value) = (GamepadAxis::LeftStickX, self.0);
            vec![pad(GamepadChange::Axis { axis, value })]
        }

        fn everything(&self) -> Vec<WindowReport> {
            let (axis, value) = (GamepadAxis::RightTrigger, self.0);
            vec![pad(GamepadChange::Stands { axis, value })]
        }

        fn is_there(&self) -> bool {
            true
        }
    }
    for (value, is_known) in [
        (f32::NAN, false),
        (f32::INFINITY, false),
        (f32::NEG_INFINITY, false),
        (0.5, true),
    ] {
        let mut app = App::new();
        app.add_plugin(InputPlugin);
        app.world_mut().insert_resource(Reader::Open {
            device: Box::new(Mutex::new(Broken(value))),
            search: Search::Since(Instant::now()),
        });
        frame(&mut app);
        frame(&mut app);
        let pads = app.world().resource::<Gamepads>();
        assert_eq!(pads.get(0).is_some(), is_known, "{value}");
    }
}
