//! A gamepad in a recording (REQ-INPUT-021, criterion 6): what the game reads while it is made
//! and while it plays, and whose gamepad it is before, between and after.

use vibe_core::{App, GamepadAxis, GamepadButton, GamepadChange, InputGate, WindowReport};
use vibe_input::{
    Gamepad, GamepadLayout, Gamepads, InputPlayer, InputPlugin, InputRecorder, InputRecording,
    StepsWait,
};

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
    each_frame(app, frames)
}

fn each_frame(app: &mut App, frames: u64) -> Vec<Read> {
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

/// REQ-SCENE-045: the game does not run before its first picture, and then everything is let go.
#[test]
fn req_input_021_what_was_done_before_the_first_picture_is_in_neither() {
    let mut app = app();
    app.insert_resource(StepsWait);
    record(&mut app);
    frame(&mut app, 0, &[GamepadChange::Connected]);
    let held = axis(GamepadAxis::RightTrigger, 0.75);
    frame(&mut app, 1, &[GamepadChange::Connected, SOUTH, held]);
    app.world_mut().remove_resource::<StepsWait>();
    let mut live = Vec::new();
    for changes in [&[][..], &[held], &[SOUTH]] {
        frame(&mut app, 1, changes);
        live.push(read(&app));
    }
    assert_eq!(live[2].0, Some(1), "pressed anew");
    let recording = stop(&mut app);
    assert_eq!(played(&mut self::app(), recording), live);
}

/// The window loses the focus between the last frame of a recording and the next one.
#[test]
fn req_input_021_the_focus_that_is_lost_at_the_end_of_a_recording_lets_go() {
    let mut app = app();
    play(&mut app, recorded(2));
    app.update();
    app.update();
    let held = [SOUTH, axis(GamepadAxis::RightTrigger, 0.75)];
    admit(&mut app, 4, &held);
    InputGate::default().admit(app.world_mut(), WindowReport::Focused(false));
    app.update();
    let (_, pads) = read(&app);
    assert_eq!(
        pads,
        [(4, [0.0; 6], false, true)],
        "a tap, and nothing is held"
    );
}

/// The game stops a recording while it loads, with the news of the gamepad told or not yet.
#[test]
fn req_input_021_a_recording_that_stops_during_a_load_keeps_no_gamepad_that_is_gone() {
    for is_told in [true, false] {
        let mut app = app();
        app.world_mut()
            .resource_mut::<InputRecorder>()
            .start_with_loads();
        frame(&mut app, 4, &[GamepadChange::Connected]);
        let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
        recorder.loads().request("town");
        app.update();
        admit(&mut app, 4, &[GamepadChange::Removed]);
        admit(&mut app, 9, &[GamepadChange::Connected]);
        if is_told {
            app.update();
        }
        app.world_mut().resource_mut::<InputRecorder>().stop();
        app.update();
        assert_eq!(ids(&app), [9], "told: {is_told}");
    }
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
    let press = WindowReport::Gamepad {
        pad: 9,
        change: SOUTH,
    };
    let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
    let seen = recorder.loads().loading_input();
    assert!(seen.is_some_and(|reports| reports.contains(&press)));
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

/// A recording is made of a game while another one plays there, which holds a button and a stick
/// that the layout of the game turns round.
#[test]
fn req_input_021_a_recording_that_starts_while_another_plays_gives_the_same_again() {
    let up = GamepadAxis::LeftStickY;
    let with_layout = || {
        let mut app = app();
        let turned = vec![up];
        let layout = GamepadLayout {
            turned,
            ..GamepadLayout::default()
        };
        let mut pads = app.world_mut().resource_mut::<Gamepads>();
        pads.set_layout(layout);
        app
    };
    let mut first = app();
    record(&mut first);
    frame(&mut first, 2, &[SOUTH, axis(up, 0.8)]);
    (0..3).for_each(|_| first.update());

    let mut app = with_layout();
    play(&mut app, stop(&mut first));
    app.update();
    assert!(read(&app).1[0].2, "the button is down");
    record(&mut app);
    let live: Vec<Read> = (0..2)
        .map(|_| {
            app.update();
            read(&app)
        })
        .collect();
    let pad = app.world().resource::<Gamepads>().get(2).expect("one");
    assert_eq!(
        (pad.raw(up), pad.pressed(GamepadButton::South)),
        (-0.8, false)
    );
    assert_eq!(played(&mut with_layout(), stop(&mut app)), live);
}

/// Without a reader, as in a test that sends what a gamepad does: nobody says again which ones
/// there are, and one can be heard of first by its button.
#[test]
fn req_input_021_a_gamepad_stays_known_at_a_start_and_in_a_wait() {
    let mut app = app();
    frame(&mut app, 4, &[GamepadChange::Connected]);
    record(&mut app);
    app.update();
    assert_eq!(ids(&app), [4], "at the start of a recording");
    app.insert_resource(StepsWait);
    frame(&mut app, 9, &[SOUTH]);
    assert_eq!(ids(&app), [4, 9], "in a wait");
    app.world_mut().remove_resource::<StepsWait>();
    app.update();
    let now = read(&app);
    assert!(now.1.iter().all(|pad| !pad.2), "its press is not told");
    let again = played(&mut self::app(), stop(&mut app));
    assert_eq!(again.last(), Some(&now));
}

fn record_with_loads(app: &mut App) {
    let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
    recorder.start_with_loads();
}

fn play_with_loads(app: &mut App, recording: InputRecording) {
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play_with_loads(recording);
}

/// Two gamepads that are held, the second in hand, and a load after the first step. In the
/// last of its four steps the first one presses South anew.
fn recorded_with_a_load() -> InputRecording {
    let pull = axis(GamepadAxis::RightTrigger, 0.75);
    let mut app = app();
    record_with_loads(&mut app);
    admit(&mut app, 2, &[SOUTH, pull]);
    frame(&mut app, 5, &[SOUTH, pull]);
    let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
    let visit = recorder.loads().request("town");
    recorder.loads().ready(&visit);
    (0..2).for_each(|_| app.update());
    frame(&mut app, 2, &[SOUTH]);
    stop(&mut app)
}

fn player(app: &mut App) -> &mut InputPlayer {
    app.world_mut().resource_mut::<InputPlayer>().into_inner()
}

/// What a game reads that plays this recording, whose load takes `frames` frames. Before the frame
/// `from` it starts a recording.
fn played_with_a_load(
    app: &mut App,
    frames: usize,
    (from, start): (usize, fn(&mut App)),
) -> Vec<Read> {
    play_with_loads(app, recorded_with_a_load());
    let mut visit = None;
    let mut live = Vec::new();
    for frame in 0..frames + 4 {
        if frame == from {
            start(app);
        }
        if frame == 1 {
            visit = Some(player(app).loads().request("town"));
        }
        if frame == frames + 1 {
            let visit = visit.take().expect("a load");
            player(app).loads().ready(&visit);
        }
        app.update();
        live.push(read(app));
    }
    live
}

/// The recording that plays has the load, and the game lets go there. The one that is made has
/// no load of its own that says so, and can start before the load, with it, in it and after it.
#[test]
fn req_input_021_a_load_of_the_recording_that_plays_is_in_the_one_that_is_made() {
    for frames in 0..4 {
        for from in 0..frames + 4 {
            check_load(frames, from, record, play);
            check_load(frames, from, record_with_loads, play_with_loads);
        }
    }
}

fn check_load(frames: usize, from: usize, start: fn(&mut App), play: fn(&mut App, InputRecording)) {
    let mut app = app();
    let live = played_with_a_load(&mut app, frames, (from, start));
    let what = format!("a load of {frames} frames, recorded from {from}: {live:?}");
    let is_still = |pad: &(u32, [f32; 6], bool, bool)| pad.1 == [0.0; 6] && !pad.2 && !pad.3;
    let (last, loaded) = live[1..].split_last().expect("four steps");
    let is_right = |read: &Read| read.1.len() == 2 && read.1.iter().all(is_still);
    assert!(loaded.iter().all(is_right), "{what}");
    // A recording starts with nothing in the hand, and then the first one is taken.
    let in_hand = if from == 0 { 5 } else { 2 };
    assert!(from > 1 || loaded[0].0 == Some(in_hand), "{what}");
    assert!(last.0 == Some(2) && last.1[0].2, "pressed anew, {what}");

    let (made, mut again) = (stop(&mut app), self::app());
    let count = made.frame_count();
    play(&mut again, made);
    assert_eq!(each_frame(&mut again, count), live[from..], "{what}");
}

/// A file can have a value that is none, which would leave the recording of it unreadable.
#[test]
fn req_input_022_a_value_in_a_file_that_is_no_number_gets_into_no_recording() {
    let (_, tape) = recorded_live(&[], &[&[(0, axis(GamepadAxis::LeftStickX, 0.5))]]);
    let text = tape.to_json();
    assert_eq!(text.matches("0.5").count(), 1, "{text}");
    let tape = InputRecording::from_json(&text.replace("0.5", "1e39")).expect("a recording");
    let mut app = app();
    record(&mut app);
    play(&mut app, tape);
    app.update();
    let now = read(&app);
    assert_eq!(played(&mut self::app(), stop(&mut app)), [now]);
}
