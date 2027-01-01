//! What a gamepad does around the end of a recording, of its playing and of a wait
//! (REQ-INPUT-021, criterion 6): nothing of it is lost and nothing of it stays behind.

use vibe_core::{App, GamepadAxis, GamepadButton, GamepadChange, InputGate, WindowReport};
use vibe_input::{
    Gamepad, GamepadLayout, Gamepads, InputPlayer, InputPlugin, InputRecorder, InputRecording,
    StepsWait,
};

const SOUTH: GamepadChange = GamepadChange::Button {
    button: GamepadButton::South,
    pressed: true,
};
const SOUTH_UP: GamepadChange = GamepadChange::Button {
    button: GamepadButton::South,
    pressed: false,
};
const THROTTLE: GamepadChange = GamepadChange::Axis {
    axis: GamepadAxis::RightTrigger,
    value: 0.75,
};
const CONNECTED: GamepadChange = GamepadChange::Connected;

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app
}

/// Hands reports over between two frames, as the window loop does.
fn admit(app: &mut App, report: WindowReport) {
    InputGate::default().admit(app.world_mut(), report);
}

fn change(app: &mut App, pad: u32, changes: &[GamepadChange]) {
    for &change in changes {
        admit(app, WindowReport::Gamepad { pad, change });
    }
}

fn recorder(app: &mut App) -> &mut InputRecorder {
    app.world_mut().resource_mut::<InputRecorder>().into_inner()
}

/// The gamepad in hand, of each gamepad its id, right trigger, and South down and new, and the
/// gamepads whose South was let go of.
type Read = (Option<u32>, Vec<(u32, f32, bool, bool)>, Vec<u32>);

fn read(app: &App) -> Read {
    let pads = app.world().resource::<Gamepads>();
    let south = GamepadButton::South;
    let of = |pad: &Gamepad| {
        let trigger = pad.raw(GamepadAxis::RightTrigger);
        (
            pad.id(),
            trigger,
            pad.pressed(south),
            pad.just_pressed(south),
        )
    };
    let released = pads.iter().filter(|pad| pad.just_released(south));
    (
        pads.in_hand().map(Gamepad::id),
        pads.iter().map(of).collect(),
        released.map(Gamepad::id).collect(),
    )
}

fn step(app: &mut App) -> Read {
    app.update();
    read(app)
}

/// A recording of three frames with gamepad 2, in version 2 `with_loads`.
fn tape(with_loads: bool) -> InputRecording {
    let mut app = app();
    begin(&mut app, if with_loads { Next::Load } else { Next::Start });
    change(&mut app, 2, &[CONNECTED]);
    (0..3).for_each(|_| app.update());
    recorder(&mut app).stop()
}

fn play(app: &mut App, recording: InputRecording) {
    let recording = InputRecording::from_json(&recording.to_json()).expect("a recording");
    let mut player = app.world_mut().resource_mut::<InputPlayer>();
    if recording.to_json().contains("\"waits\"") {
        player.play_with_loads(recording);
    } else {
        player.play(recording);
    }
}

/// What the game does right after a recording.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Next {
    Nothing,
    Play,
    PlayWithLoads,
    Start,
    /// Starts a recording with loads.
    Load,
}

fn begin(app: &mut App, next: Next) {
    match next {
        Next::Nothing => {}
        Next::Play => play(app, tape(false)),
        Next::PlayWithLoads => play(app, tape(true)),
        Next::Start => recorder(app).start(),
        Next::Load => recorder(app).start_with_loads(),
    }
}

/// A recording that ended during a load, in which gamepad 4 was connected, before the next frame.
fn ended_in_a_load(is_told: bool, fails: bool) -> App {
    let mut app = app();
    recorder(&mut app).start_with_loads();
    app.update();
    let visit = recorder(&mut app).loads().request("town");
    app.update();
    change(&mut app, 4, &[CONNECTED]);
    if is_told {
        app.update();
    }
    if fails {
        recorder(&mut app).loads().fail(&visit, "no such town");
    } else {
        recorder(&mut app).stop();
    }
    app
}

/// Every way in which a recording ends in a load and something follows: whether the game was
/// told of gamepad 4, whether the load failed, whether the change comes before what follows.
fn crossings(next: &[Next]) -> Vec<(bool, bool, bool, Next)> {
    let mut all = Vec::new();
    for &next in next {
        for bits in 0..8 {
            all.push((bits & 1 > 0, bits & 2 > 0, bits & 4 > 0, next));
        }
    }
    all
}

#[test]
fn req_input_021_a_gamepad_that_left_after_a_load_is_in_nothing_that_follows() {
    use Next::{Load, Nothing, Play, PlayWithLoads, Start};
    let mut wrong = Vec::new();
    for case in crossings(&[Nothing, Play, PlayWithLoads, Start, Load]) {
        let (is_told, fails, is_before, next) = case;
        let mut app = ended_in_a_load(is_told, fails);
        if is_before {
            change(&mut app, 4, &[GamepadChange::Removed]);
        }
        begin(&mut app, next);
        if !is_before {
            change(&mut app, 4, &[GamepadChange::Removed]);
        }
        let mut seen: Vec<Read> = (0..3).map(|_| step(&mut app)).collect();
        if matches!(next, Start | Load) {
            let recording = recorder(&mut app).stop();
            let mut again = self::app();
            play(&mut again, recording);
            seen.extend((0..3).map(|_| step(&mut again)));
        }
        if seen
            .iter()
            .any(|(_, pads, _)| pads.iter().any(|p| p.0 == 4))
        {
            wrong.push(case);
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:?}", wrong.len());
}

#[test]
fn req_input_021_what_is_done_after_a_load_counts_in_what_follows() {
    for case in crossings(&[Next::Nothing, Next::Start, Next::Load]) {
        let (is_told, fails, is_before, next) = case;
        let mut app = ended_in_a_load(is_told, fails);
        if !is_before {
            begin(&mut app, next);
        }
        change(&mut app, 4, &[GamepadChange::Removed]);
        change(&mut app, 9, &[CONNECTED, SOUTH, THROTTLE]);
        if is_before {
            begin(&mut app, next);
        }
        let mut live = vec![step(&mut app)];
        assert_eq!(
            live[0],
            (Some(9), vec![(9, 0.75, true, true)], vec![]),
            "{case:?}"
        );
        change(&mut app, 9, &[SOUTH_UP]);
        live.push(step(&mut app));
        assert_eq!(live[1].1, [(9, 0.75, false, false)], "{case:?}");
        if next != Next::Nothing {
            let recording = recorder(&mut app).stop();
            let mut again = self::app();
            play(&mut again, recording);
            let again = [step(&mut again), step(&mut again)];
            assert_eq!(again[..], live, "{case:?}");
        }
    }
}

#[test]
fn req_input_021_a_focus_that_is_lost_after_a_load_lets_go() {
    for (is_told, fails, _, next) in crossings(&[Next::Nothing, Next::Start, Next::Load]) {
        let mut app = ended_in_a_load(is_told, fails);
        begin(&mut app, next);
        change(&mut app, 9, &[SOUTH, THROTTLE]);
        admit(&mut app, WindowReport::Focused(false));
        let (_, pads, _) = step(&mut app);
        let pad = pads.iter().find(|pad| pad.0 == 9);
        assert_eq!(pad, Some(&(9, 0.0, false, true)), "{next:?}: only a tap");
    }
}

#[test]
fn req_input_021_a_recording_that_failed_before_its_first_frame_forgets_no_gamepad() {
    let mut app = app();
    recorder(&mut app).start_with_loads();
    let visit = recorder(&mut app).loads().request("town");
    recorder(&mut app).loads().fail(&visit, "no such town");
    change(&mut app, 4, &[CONNECTED, THROTTLE]);
    for _ in 0..3 {
        assert_eq!(step(&mut app).1, [(4, 0.75, false, false)]);
    }
}

/// The recording ends before its first frame, so all that came is for the game.
#[test]
fn req_input_021_what_came_for_a_recording_that_never_began_is_not_lost() {
    let pad = |pad, change| WindowReport::Gamepad { pad, change };
    let lost = [(4, 0.0, false, false)];
    let both = [(4, 0.75, true, false), (9, 0.0, false, false)];
    let up = GamepadChange::Axis {
        axis: GamepadAxis::RightTrigger,
        value: 0.0,
    };
    let cases: [(&[WindowReport], &[_]); 4] = [
        (&[WindowReport::Focused(false)], &lost),
        (&[pad(4, SOUTH_UP), pad(4, up)], &lost),
        (&[pad(4, GamepadChange::Removed)], &[]),
        (&[pad(9, CONNECTED)], &both),
    ];
    for (reports, expected) in cases {
        for fails in [true, false] {
            let mut app = app();
            change(&mut app, 4, &[CONNECTED, SOUTH, THROTTLE]);
            app.update();
            recorder(&mut app).start_with_loads();
            let visit = recorder(&mut app).loads().request("town");
            for &report in reports {
                admit(&mut app, report);
            }
            if fails {
                recorder(&mut app).loads().fail(&visit, "no such town");
            } else {
                recorder(&mut app).stop();
            }
            assert_eq!(step(&mut app).1, expected, "{reports:?}");
            assert_eq!(step(&mut app).1, expected, "{reports:?}");
            // And what follows comes after it.
            change(&mut app, 4, &[GamepadChange::Removed]);
            assert!(step(&mut app).1.iter().all(|pad| pad.0 != 4));
        }
    }
}

/// The playing is stopped before its first frame, so all that came is for the game.
#[test]
fn req_input_021_what_came_for_a_playing_that_never_began_is_not_lost() {
    let removed = [WindowReport::Gamepad {
        pad: 4,
        change: GamepadChange::Removed,
    }];
    let away = [WindowReport::Focused(false)];
    for with_loads in [true, false] {
        for (reports, expected) in [(removed, &[][..]), (away, &[(4, 0.0, false, false)])] {
            let mut app = app();
            change(&mut app, 4, &[CONNECTED, SOUTH, THROTTLE]);
            app.update();
            play(&mut app, tape(with_loads));
            if with_loads {
                let mut player = app.world_mut().resource_mut::<InputPlayer>();
                player.loads().request("town");
            }
            reports.map(|report| admit(&mut app, report));
            app.world_mut().resource_mut::<InputPlayer>().stop();
            for _ in 0..3 {
                assert_eq!(step(&mut app).1, expected, "{with_loads}, {reports:?}");
            }
        }
    }
}

/// What the machine does just before the playing is asked for, with or without a recording that
/// ended in a load before it.
#[test]
fn req_input_021_what_the_machine_did_before_a_recording_plays_is_not_in_it() {
    for with_loads in [true, false] {
        let mut clean = app();
        play(&mut clean, tape(with_loads));
        let clean: Vec<Read> = (0..3).map(|_| step(&mut clean)).collect();
        let before: [fn() -> App; 3] = [
            app,
            || ended_in_a_load(true, true),
            || ended_in_a_load(false, false),
        ];
        for before in before {
            let mut app = before();
            change(&mut app, 4, &[GamepadChange::Removed]);
            change(&mut app, 9, &[CONNECTED, SOUTH, THROTTLE]);
            change(&mut app, 2, &[SOUTH, THROTTLE]);
            play(&mut app, tape(with_loads));
            let seen: Vec<Read> = (0..3).map(|_| step(&mut app)).collect();
            assert_eq!(seen, clean, "with loads: {with_loads}");
        }
    }
}

/// A stick that is let go of for a wait is not taken up, and every button of the device that
/// counts as the same one of the game is let go of.
#[test]
fn req_input_021_letting_go_for_a_wait_leaves_the_hand_and_every_button_up() {
    let axis = |axis, value| GamepadChange::Axis { axis, value };
    let diagonal = [
        axis(GamepadAxis::LeftStickX, 0.6),
        axis(GamepadAxis::LeftStickY, 0.6),
    ];
    let east = GamepadChange::Button {
        button: GamepadButton::East,
        pressed: true,
    };
    let layout = GamepadLayout {
        buttons: vec![(GamepadButton::East, GamepadButton::South)],
        ..GamepadLayout::default()
    };
    let with_layout = || {
        let mut app = app();
        let mut pads = app.world_mut().resource_mut::<Gamepads>();
        pads.set_layout(layout.clone());
        app
    };
    let mut app = with_layout();
    recorder(&mut app).start();
    change(&mut app, 0, &diagonal);
    change(&mut app, 1, &[SOUTH, east]);
    let mut live = vec![step(&mut app)];
    app.insert_resource(StepsWait);
    (0..2).for_each(|_| app.update());
    app.world_mut().remove_resource::<StepsWait>();
    live.extend((0..2).map(|_| step(&mut app)));
    for read in &live[1..] {
        assert_eq!(read.0, Some(1));
        assert!(read.1.iter().all(|pad| !pad.2));
    }
    assert_eq!(live[1].2, [1], "one edge for the two");
    let recording = recorder(&mut app).stop();
    let mut again = with_layout();
    play(&mut again, recording);
    let again: Vec<Read> = live.iter().map(|_| step(&mut again)).collect();
    assert_eq!(again, live);
}

/// The window loses the focus between the last frame of a recording and the next one.
#[test]
fn req_input_021_a_focus_that_is_lost_and_got_after_a_recording_leaves_nothing_held() {
    for comes_back_at_once in [true, false] {
        for with_loads in [true, false] {
            let mut app = app();
            play(&mut app, tape(with_loads));
            (0..3).for_each(|_| app.update());
            let mut gate = InputGate::default();
            let mut say = |app: &mut App, report| gate.admit(app.world_mut(), report);
            for change in [CONNECTED, SOUTH, THROTTLE] {
                say(&mut app, WindowReport::Gamepad { pad: 4, change });
            }
            say(&mut app, WindowReport::Focused(false));
            if !comes_back_at_once {
                app.update();
            }
            say(&mut app, WindowReport::Focused(true));
            let (_, pads, _) = step(&mut app);
            assert_eq!((pads[0].0, pads[0].1, pads[0].2), (4, 0.0, false));
            let (_, pads, _) = step(&mut app);
            assert_eq!(pads, [(4, 0.0, false, false)]);
        }
    }
}

type Changes<'a> = &'a [&'a [GamepadChange]];
const HELD: Changes = &[&[CONNECTED, SOUTH, THROTTLE], &[]];
const TAP: Changes = &[&[CONNECTED, SOUTH], &[SOUTH_UP]];
const LET_GO: Changes = &[&[SOUTH_UP], &[]];
const HELD_ON: Changes = &[&[], &[]];

/// Records `before`, a wait of the steps with `during` on gamepad 1, and a press after it.
/// Gives what the game read in each frame that is a step, and the recording.
fn recorded_with_a_wait(
    next: Next,
    before: Changes,
    during: Changes,
) -> (Vec<Read>, InputRecording) {
    let mut app = app();
    begin(&mut app, next);
    change(&mut app, 0, &[CONNECTED]);
    let mut live = Vec::new();
    for changes in before {
        change(&mut app, 1, changes);
        live.push(step(&mut app));
    }
    app.insert_resource(StepsWait);
    for changes in during {
        change(&mut app, 1, changes);
        let (_, pads, _) = step(&mut app);
        let is_still = |pad: &(u32, f32, bool, bool)| pad.1 == 0.0 && !pad.2 && !pad.3;
        assert!(pads.iter().all(is_still), "{during:?}: {pads:?}");
    }
    app.world_mut().remove_resource::<StepsWait>();
    for changes in [&[][..], &[SOUTH_UP], &[SOUTH]] {
        change(&mut app, 1, changes);
        live.push(step(&mut app));
    }
    (live, recorder(&mut app).stop())
}

/// What the game reads in the steps of a recording, with a wait of `frames` after `before`.
fn played_with_a_wait(recording: InputRecording, before: usize, frames: usize) -> Vec<Read> {
    let steps = recording.frame_count() as usize;
    let mut app = app();
    play(&mut app, recording);
    let mut read: Vec<Read> = (0..before).map(|_| step(&mut app)).collect();
    app.insert_resource(StepsWait);
    (0..frames).for_each(|_| app.update());
    app.world_mut().remove_resource::<StepsWait>();
    read.extend((before..steps).map(|_| step(&mut app)));
    read
}

#[test]
fn req_input_021_a_press_while_the_steps_wait_is_in_neither_the_game_nor_the_recording() {
    let gone: Changes = &[&[SOUTH], &[GamepadChange::Removed]];
    let cases = [
        (&[][..], HELD, Some(0)),
        (gone, HELD, Some(0)),
        (&[], TAP, Some(0)),
        (gone, TAP, Some(0)),
        // Pressed before the wait, and let go of during it.
        (&[&[SOUTH]], LET_GO, Some(1)),
        (&[&[SOUTH, THROTTLE]], LET_GO, Some(1)),
        // Or held through it.
        (&[&[SOUTH, THROTTLE]], HELD_ON, Some(1)),
    ];
    for next in [Next::Start, Next::Load] {
        for (before, during, in_hand) in cases {
            let (live, recording) = recorded_with_a_wait(next, before, during);
            let after = &live[before.len()..];
            assert_eq!((after[0].0, after[2].0), (in_hand, Some(1)), "{during:?}");
            let is_let_go = in_hand == Some(1);
            assert_eq!(after[0].2.len(), usize::from(is_let_go), "{during:?}");
            // The game that plays it waits as long, longer, or not at all.
            for frames in [0, 2, 5] {
                let recording = InputRecording::from_json(&recording.to_json()).expect("one");
                let again = played_with_a_wait(recording, before.len(), frames);
                assert_eq!(again, live, "{next:?}, {before:?}, {during:?}, {frames}");
            }
        }
    }
}
