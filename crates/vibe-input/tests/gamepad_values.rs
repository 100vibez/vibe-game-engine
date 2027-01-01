//! A value of a stick or a trigger that is no finite number, at every door by which one can come
//! in from outside this crate (REQ-INPUT-022, criterion 6), and the finite ones at the ends of
//! the range, which a file keeps. The door of the device is tested beside its reader.

mod common;

use std::path::Path;

use vibe_core::{App, GamepadAxis, GamepadChange, InputGate, WindowReport};
use vibe_input::{
    Gamepads, InputLoads, InputPlayer, InputPlugin, InputRecorder, InputRecording, RecordingError,
};

use common::TestFolder;

const PAD: u32 = 9;
const AXIS: GamepadAxis = GamepadAxis::LeftStickX;
const WRONG: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app
}

/// What can have a value: a stick that moved, and where one stands.
fn both(value: f32) -> [GamepadChange; 2] {
    [
        GamepadChange::Axis { axis: AXIS, value },
        GamepadChange::Stands { axis: AXIS, value },
    ]
}

fn report(change: GamepadChange) -> WindowReport {
    WindowReport::Gamepad { pad: PAD, change }
}

fn through_the_gate(app: &mut App, change: GamepadChange) {
    InputGate::default().admit(app.world_mut(), report(change));
}

fn value(app: &App) -> Option<f32> {
    let pad = app.world().resource::<Gamepads>().get(PAD);
    pad.map(|pad| pad.raw(AXIS))
}

/// The gate of the window, an event that a program sends, and the state of the gamepads itself.
#[test]
fn req_input_022_no_door_to_the_game_lets_in_a_value_that_is_no_number() {
    let doors: [(&str, fn(&mut App, GamepadChange)); 3] = [
        ("the gate", through_the_gate),
        ("an event", |app, change| {
            app.world_mut().send_event(report(change));
        }),
        ("the state", |app, change| {
            let mut pads = app.world_mut().resource_mut::<Gamepads>();
            pads.process(PAD, change);
        }),
    ];
    for (door, enter) in doors {
        let after = |change| {
            let mut app = app();
            enter(&mut app, change);
            app.update();
            value(&app)
        };
        for change in WRONG.into_iter().flat_map(both) {
            assert_eq!(after(change), None, "{door}: {change:?}");
        }
        for change in both(0.5) {
            assert_eq!(after(change), Some(0.5), "{door}: {change:?}");
        }
    }
}

/// The view of a load at the step 1 gets these changes: of a recording that plays, or of one that
/// is made.
fn seen_in_a_load(plays: bool, changes: &[GamepadChange]) -> Vec<WindowReport> {
    let mut app = app();
    let world = app.world_mut();
    if plays {
        let text = r#"{"version":2,"waits":[{"step":1,"destination":"town","occurrence":0}],
            "step_nanos":10,"frame_count":5,"frames":[]}"#;
        let recording = InputRecording::from_json(text).expect("a recording");
        let mut player = world.resource_mut::<InputPlayer>();
        player.play_with_loads(recording);
    } else {
        world.resource_mut::<InputRecorder>().start_with_loads();
    }
    app.update();
    fn loads(app: &mut App, plays: bool, act: &mut dyn FnMut(&mut InputLoads)) {
        if plays {
            act(app.world_mut().resource_mut::<InputPlayer>().loads());
        } else {
            act(app.world_mut().resource_mut::<InputRecorder>().loads());
        }
    }
    loads(&mut app, plays, &mut |loads| {
        loads.request("town");
    });
    for change in changes {
        through_the_gate(&mut app, *change);
    }
    app.update();
    let mut seen = Vec::new();
    loads(&mut app, plays, &mut |loads| {
        seen = loads.loading_input().expect("a load").to_vec();
    });
    seen
}

/// The view of a load gets what the devices do past the game, so it is a door of its own.
#[test]
fn req_input_022_the_view_of_a_load_gets_no_value_that_is_no_number() {
    let [moved, stands] = both(0.5);
    for plays in [false, true] {
        for wrong in WRONG.into_iter().flat_map(both) {
            let seen = seen_in_a_load(plays, &[stands, wrong, moved]);
            let right = [report(stands), report(moved)];
            assert_eq!(seen, right, "{wrong:?}, a recording plays: {plays}");
        }
    }
}

/// The text of a file with these values of a gamepad, in the frame 3, in both versions.
fn files(values: &[(&str, &str)]) -> [String; 2] {
    let input = values.iter().map(|(kind, value)| {
        format!(
            r#"{{"gamepad":{{"pad":{PAD},"change":{{"{kind}":{{"axis":"LeftStickX","value":{value}}}}}}}}}"#
        )
    });
    let input = input.collect::<Vec<_>>().join(",");
    ["", r#""version": 2, "waits": [], "#].map(|version| {
        format!(
            r#"{{{version}"step_nanos": 10, "frame_count": 5, "frames": [{{"frame":3,"input":[{input}]}}]}}"#
        )
    })
}

/// The reasons for which this text is refused, by each way in which a file is read.
fn refusals(path: &Path, text: &str) -> [String; 3] {
    std::fs::write(path, text).expect("a file");
    let mut player = InputPlayer::default();
    let reads = [
        InputRecording::from_json(text).map(|_| ()),
        InputRecording::read_file(path).map(|_| ()),
        player.play_file(path),
    ];
    assert!(!player.is_playing(), "{text} plays");
    reads.map(|read| match read {
        Err(RecordingError::Invalid(reason)) => reason,
        other => panic!("{text} gave {other:?}"),
    })
}

/// JSON has no infinity, but it can have a number past the largest one, which is read as it.
/// Such a recording could not be written so that it is read again.
#[test]
fn req_input_022_a_file_with_a_value_past_the_largest_number_is_refused() {
    let folder = TestFolder::new("gamepad-values-refused");
    let path = folder.join("run.json");
    for (kind, other, value) in [
        ("Axis", "Stands", "1e39"),
        ("Axis", "Stands", "-1e39"),
        ("Stands", "Axis", "1e39"),
        ("Stands", "Axis", "-1e39"),
    ] {
        // Between two that are right, so that each report has to be looked at.
        let values = [(other, "0.5"), (kind, value), (other, "0.5")];
        let reasons = files(&values).map(|text| refusals(&path, &text));
        for reason in reasons.as_flattened() {
            let is_named = ["frame 3", kind, "gamepad 9"].map(|part| reason.contains(part));
            assert_eq!(is_named, [true; 3], "{reason}");
        }
    }
}

/// What the frame 3 of a recording says of the gamepad, and the bits of its value.
fn change_of(recording: &InputRecording) -> (GamepadChange, u32) {
    let [WindowReport::Gamepad { pad: PAD, change }] = recording.reports(3) else {
        panic!("no report of the gamepad: {recording:?}");
    };
    match *change {
        GamepadChange::Axis { value, .. } | GamepadChange::Stands { value, .. } => {
            (*change, value.to_bits())
        }
        other => panic!("{other:?} has no value"),
    }
}

/// The ends of the range are numbers as any other: read, written and read again they have the
/// same bits.
#[test]
fn req_input_022_a_file_keeps_every_finite_value_to_the_bit() {
    let folder = TestFolder::new("gamepad-values-kept");
    let path = folder.join("run.json");
    let smallest = f32::from_bits(1);
    let finite = [f32::MAX, f32::MIN_POSITIVE, smallest, 0.0, 0.1, 1.0];
    let values = finite.into_iter().flat_map(|value| [value, -value]);
    let all = values.flat_map(|value| {
        let kinds = ["Axis", "Stands"].into_iter().zip(both(value));
        kinds.map(move |(kind, change)| (files(&[(kind, &format!("{value:e}"))]), change, value))
    });
    for (texts, change, value) in all {
        for text in texts {
            let read = InputRecording::from_json(&text).expect("a recording");
            read.write_file(&path).expect("written");
            let again = InputRecording::read_file(&path).expect("read again");
            let right = (change, value.to_bits());
            assert_eq!([&read, &again].map(change_of), [right; 2], "{text}");
        }
    }
}
