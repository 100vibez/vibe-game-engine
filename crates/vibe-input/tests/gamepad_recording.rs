//! A gamepad in a recording (REQ-INPUT-021, criterion 6): what the game reads while it is made
//! and while it plays, and whose gamepad it is before, between and after.

use vibe_core::{App, GamepadAxis, GamepadButton, GamepadChange, InputGate, WindowReport};
use vibe_input::{Gamepad, Gamepads, InputPlayer, InputPlugin, InputRecorder, InputRecording};

const SOUTH: GamepadChange = GamepadChange::Button {
    button: GamepadButton::South,
    pressed: true,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app
}

fn axis(axis: GamepadAxis, value: f32) -> GamepadChange {
    GamepadChange::Axis { axis, value }
}

/// Hands changes over between two frames, as the window loop does.
fn admit(app: &mut App, pad: u32, changes: &[GamepadChange]) {
    for &change in changes {
        InputGate::default().admit(app.world_mut(), WindowReport::Gamepad { pad, change });
    }
}

fn frame(app: &mut App, pad: u32, changes: &[GamepadChange]) {
    admit(app, pad, changes);
    app.update();
}

fn record(app: &mut App) {
    app.world_mut().resource_mut::<InputRecorder>().start();
}

fn stop(app: &mut App) -> InputRecording {
    let recording = app.world_mut().resource_mut::<InputRecorder>().stop();
    InputRecording::from_json(&recording.to_json()).expect("a recording")
}

fn play(app: &mut App, recording: InputRecording) {
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play(recording);
}

/// A recording of two frames in which the gamepad `pad` holds its button, and stays.
fn recorded(pad: u32) -> InputRecording {
    let mut app = app();
    record(&mut app);
    frame(&mut app, pad, &[SOUTH]);
    frame(&mut app, pad, &[]);
    stop(&mut app)
}

fn ids(app: &App) -> Vec<u32> {
    let pads = app.world().resource::<Gamepads>();
    pads.iter().map(Gamepad::id).collect()
}

/// Everything that a game reads of the gamepads in a frame.
type Read = (Option<u32>, Vec<(u32, [f32; 6], bool, bool)>);

fn read(app: &App) -> Read {
    let pads = app.world().resource::<Gamepads>();
    let of = |pad: &Gamepad| {
        let raw = GamepadAxis::ALL.map(|axis| pad.raw(axis));
        let south = GamepadButton::South;
        (pad.id(), raw, pad.pressed(south), pad.just_pressed(south))
    };
    (
        pads.in_hand().map(Gamepad::id),
        pads.iter().map(of).collect(),
    )
}

/// What the game reads in each frame of the playing of `recording`.
fn played(app: &mut App, recording: InputRecording) -> Vec<Read> {
    let frames = recording.frame_count();
    play(app, recording);
    let each = |_| {
        app.update();
        read(app)
    };
    (0..frames).map(each).collect()
}

/// Records a frame for each of `frames`, with `before` just before the recording.
fn recorded_live(
    before: &[(u32, GamepadChange)],
    frames: &[&[(u32, GamepadChange)]],
) -> (Vec<Read>, InputRecording) {
    let mut app = app();
    for &(pad, change) in before {
        frame(&mut app, pad, &[change]);
    }
    record(&mut app);
    let mut live = Vec::new();
    for changes in frames {
        for &(pad, change) in *changes {
            admit(&mut app, pad, &[change]);
        }
        app.update();
        live.push(read(&app));
    }
    (live, stop(&mut app))
}

#[test]
fn req_input_021_a_recording_gives_every_frame_the_same_gamepad_again() {
    let released = GamepadChange::Button {
        button: GamepadButton::South,
        pressed: false,
    };
    let (live, recording) = recorded_live(
        &[],
        &[
            &[
                (0, GamepadChange::Connected),
                (0, axis(GamepadAxis::LeftStickX, 0.123_456_79)),
            ],
            &[(0, axis(GamepadAxis::RightTrigger, 0.7)), (0, SOUTH)],
            &[],
            &[
                (0, released),
                (0, axis(GamepadAxis::LeftStickX, -0.9)),
                (0, axis(GamepadAxis::RightTrigger, 0.02)),
            ],
            &[(0, GamepadChange::Removed)],
        ],
    );
    assert_eq!(live[0].1[0].1[0], 0.123_456_79, "inside the dead zone");
    let mut app = app();
    // Another gamepad is in hand when the recording starts, with a trigger held.
    frame(&mut app, 7, &[axis(GamepadAxis::RightTrigger, 1.0)]);
    assert_eq!(played(&mut app, recording), live);
}

#[test]
fn req_input_021_what_was_held_before_a_recording_is_in_neither_the_game_nor_the_recording() {
    let connected = GamepadChange::Connected;
    let (live, recording) = recorded_live(
        &[(0, SOUTH)],
        &[
            &[],
            &[(0, connected)],
            &[(0, axis(GamepadAxis::LeftStickX, 0.5))],
        ],
    );
    assert!(!live[1].1[0].2, "it counts when it is pressed anew");
    assert_eq!(played(&mut app(), recording), live);
}

#[test]
fn req_input_021_the_gamepad_in_hand_is_the_same_when_a_recording_plays() {
    let connected = GamepadChange::Connected;
    let (live, recording) = recorded_live(
        &[(0, connected), (1, SOUTH)],
        &[&[(0, connected), (1, connected)], &[]],
    );
    assert_eq!(played(&mut app(), recording), live);
}

#[test]
fn req_input_022_a_value_that_is_no_number_is_not_recorded() {
    let x = GamepadAxis::LeftStickX;
    let (live, recording) = recorded_live(&[], &[&[(0, axis(x, 0.4))], &[(0, axis(x, f32::NAN))]]);
    assert_eq!(live[1].1[0].1[0], 0.4);
    assert_eq!(played(&mut app(), recording), live);
}

#[test]
fn req_input_021_no_gamepad_of_the_machine_is_in_a_recording_that_plays() {
    let mut app = app();
    play(&mut app, recorded(2));
    for pad in [4, 5] {
        frame(&mut app, pad, &[axis(GamepadAxis::RightTrigger, 1.0)]);
        assert_eq!(ids(&app), [2], "with {pad} moved before the frame");
    }
}

#[test]
fn req_input_021_nothing_of_a_recording_is_left_and_the_first_press_after_it_counts() {
    let mut app = app();
    play(&mut app, recorded(2));
    app.update();
    app.update();
    assert_eq!(ids(&app), [2]);
    frame(&mut app, 4, &[SOUTH]);
    assert_eq!(ids(&app), [4]);
    let (in_hand, pads) = read(&app);
    assert_eq!((in_hand, pads[0].3), (Some(4), true), "just pressed");
}

#[test]
fn req_input_021_a_recording_that_follows_another_has_only_its_own_gamepads() {
    let mut app = app();
    play(&mut app, recorded(3));
    app.update();
    app.update();
    play(&mut app, recorded(7));
    app.update();
    assert_eq!(ids(&app), [7]);
}

/// REQ-INPUT-020: the loading view alone has the input during a load.
#[test]
fn req_input_021_a_gamepad_that_is_unplugged_during_a_load_is_gone_after_it() {
    let mut app = app();
    app.world_mut()
        .resource_mut::<InputRecorder>()
        .start_with_loads();
    let mut live = Vec::new();
    frame(&mut app, 4, &[GamepadChange::Connected]);
    live.push(read(&app));
    let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
    let visit = recorder.loads().request("town");
    frame(&mut app, 4, &[GamepadChange::Removed]);
    frame(&mut app, 9, &[GamepadChange::Connected, SOUTH]);
    let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
    recorder.loads().ready(&visit);
    for _ in 0..2 {
        app.update();
        live.push(read(&app));
        assert_eq!(ids(&app), [9]);
        assert!(
            !read(&app).1[0].2,
            "a press of the load is not one of the game"
        );
    }

    let recording = stop(&mut app);
    let mut app = self::app();
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play_with_loads(recording);
    app.update();
    let mut again = vec![read(&app)];
    let mut player = app.world_mut().resource_mut::<InputPlayer>();
    let visit = player.loads().request("town");
    frame(&mut app, 5, &[GamepadChange::Connected]);
    let mut player = app.world_mut().resource_mut::<InputPlayer>();
    player.loads().ready(&visit);
    for _ in 0..2 {
        app.update();
        again.push(read(&app));
    }
    assert_eq!(again, live);
}
