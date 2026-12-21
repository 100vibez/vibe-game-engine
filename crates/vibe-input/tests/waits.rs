//! REQ-INPUT-020. Real input goes through the same gate as the window.
use std::time::Duration;
use vibe_core::{App, Clock, FixedTime, InputGate, InputSource, Time};
use vibe_input::{
    InputPlayer, InputPlugin, InputRecorder, InputRecording, KeyCode, Keyboard, Mouse, MouseButton,
    TouchPhase, Touches, WindowReport,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.insert_resource(Clock::with_frames_of(Duration::from_millis(12)));
    app
}

fn key(key: KeyCode, pressed: bool) -> WindowReport {
    WindowReport::Key { key, pressed }
}

fn button(pressed: bool) -> WindowReport {
    WindowReport::MouseButton {
        button: MouseButton::Left,
        pressed,
    }
}

fn touch(phase: TouchPhase) -> WindowReport {
    WindowReport::Touch {
        id: 7,
        x: 1.,
        y: 2.,
        phase,
    }
}

fn file() -> InputRecording {
    let mut app = app();
    let mut gate = InputGate::default();
    app.world_mut()
        .resource_mut::<InputRecorder>()
        .start_with_loads();
    for step in 0..4 {
        if step == 0 || step == 2 {
            let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
            let visit = recorder.loads().request("town");
            recorder.loads().ready(&visit);
        }
        if step >= 2 {
            gate.admit(app.world_mut(), key(KeyCode::Space, step == 2));
        }
        app.update();
    }
    app.world_mut().resource_mut::<InputRecorder>().stop()
}

#[test]
fn req_input_020_file() {
    let recording = file();
    let text = recording.to_json();
    let read = InputRecording::from_json(&text).expect("two waits");
    assert_eq!(recording, read);
    assert_eq!(text, read.to_json());
    assert_eq!(read.frame_count(), 4);
    assert!(read.reports(1).is_empty());
    assert_eq!(read.reports(3), [key(KeyCode::Space, false)]);
    for (from, to) in [
        ("version\": 2", "version\": 3"),
        ("version\": 2,", ""),
        ("town", " "),
        ("\"destination\":\"town\",", ""),
        ("occurrence\":1", "occurrence\":0"),
        ("step\":2", "step\":0"),
        ("step\":0", "step\":3"),
        ("step\":2", "step\":4"),
        ("step\":2", "step\":5"),
    ] {
        let bad = text.replacen(from, to, 1);
        assert_ne!(bad, text);
        assert!(InputRecording::from_json(&bad).is_err(), "{bad}");
    }
    let mut app = app();
    app.world_mut().resource_mut::<InputPlayer>().play(read);
    app.update();
    let mut player = app.world_mut().resource_mut::<InputPlayer>();
    assert!(!player.is_playing() && !player.has_ended());
    assert!(player.loads().failure().is_some());
    assert_eq!(player.frames_played(), 0);
}

#[test]
fn req_input_020_controls_survive_only_a_fresh_press() {
    for during in [true, false] {
        let mut app = self::app();
        let mut gate = InputGate::default();
        app.world_mut()
            .resource_mut::<InputRecorder>()
            .start_with_loads();
        let presses = [
            key(KeyCode::W, true),
            button(true),
            touch(TouchPhase::Started),
        ];
        for r in presses {
            gate.admit(app.world_mut(), r);
        }
        app.update();
        let visit = app
            .world_mut()
            .resource_mut::<InputRecorder>()
            .loads()
            .request("yard");
        gate.admit(app.world_mut(), WindowReport::PointerMoved { x: 3., y: 4. });
        gate.admit(
            app.world_mut(),
            WindowReport::Scrolled {
                x: 3.,
                y: 4.,
                unit: vibe_core::ScrollUnit::Lines,
                phase: vibe_core::TouchPhase::Moved,
            },
        );
        for r in presses {
            gate.admit(app.world_mut(), r);
        }
        finish_controls(&mut app, &mut gate, presses, during, &visit);
    }
}

fn finish_controls(
    app: &mut App,
    gate: &mut InputGate,
    presses: [WindowReport; 3],
    during: bool,
    visit: &vibe_input::InputVisit,
) {
    let up = [
        key(KeyCode::W, false),
        button(false),
        touch(TouchPhase::Ended),
    ];
    if during {
        for r in up {
            gate.admit(app.world_mut(), r);
        }
    }
    app.update();
    neutral(app);
    app.world_mut()
        .resource_mut::<InputRecorder>()
        .loads()
        .ready(visit);
    if !during {
        for r in presses.into_iter().chain(up) {
            gate.admit(app.world_mut(), r);
        }
    }
    app.update();
    neutral(app);
    for r in presses {
        gate.admit(app.world_mut(), r);
    }
    app.update();
    let saved = app.world_mut().resource_mut::<InputRecorder>().stop();
    assert_eq!(saved.frame_count(), 3);
    assert_eq!(saved.reports(1), []);
    assert_eq!(saved.reports(2), presses);
    replay_controls(saved);
}

fn replay_controls(saved: InputRecording) {
    let mut other = self::app();
    other
        .world_mut()
        .resource_mut::<InputPlayer>()
        .play_with_loads(saved);
    other.update();
    {
        let mut player = other.world_mut().resource_mut::<InputPlayer>();
        let token = player.loads().request("yard");
        player.loads().ready(&token);
    }
    other.update();
    neutral(&other);
    other.update();
    assert!(other
        .world()
        .resource::<Keyboard>()
        .just_pressed(KeyCode::W));
}

fn neutral(app: &App) {
    let keyboard = app.world().resource::<Keyboard>();
    assert!(!keyboard.pressed(KeyCode::W) && !keyboard.just_released(KeyCode::W));
    let mouse = app.world().resource::<Mouse>();
    assert!(!mouse.pressed(MouseButton::Left) && !mouse.just_released(MouseButton::Left));
    assert_eq!(mouse.position(), (0., 0.));
    assert_eq!(mouse.scroll(), (0., 0.));
    let touches = app.world().resource::<Touches>();
    assert!(!touches.is_touching() && touches.just_ended().is_empty());
}

#[test]
fn req_input_020_controls_cancel_before_ready_and_restore() {
    for quit in [button(true), key(KeyCode::Enter, true)] {
        let mut app = self::app();
        let mut gate = InputGate::default();
        app.world_mut()
            .resource_mut::<FixedTime>()
            .set_step(Duration::from_millis(50));
        app.update();
        let visit = {
            let mut player = app.world_mut().resource_mut::<InputPlayer>();
            player.play_with_loads(file());
            player.loads().request("town")
        };
        app.update();
        assert_eq!(app.world().resource::<Time>().delta(), Duration::ZERO);
        gate.admit(app.world_mut(), quit);
        app.update();
        neutral(&app);
        {
            let mut player = app.world_mut().resource_mut::<InputPlayer>();
            assert_eq!(player.loads().loading_input(), Some(&[quit][..]));
            player.loads().ready(&visit);
            player.loads().fail(&visit, "cancelled");
            player.loads().ready(&visit);
            assert!(!player.is_playing() && !player.has_ended());
            assert_eq!(player.loads().failure(), Some("step 0 (town): cancelled"));
            assert_eq!(player.frames_played(), 0);
        }
        app.update();
        assert_eq!(
            app.world().resource::<Time>().delta(),
            Duration::from_millis(12)
        );
        assert_eq!(
            app.world().resource::<FixedTime>().step(),
            Duration::from_millis(50)
        );
        assert_eq!(*app.world().resource::<InputSource>(), InputSource::Window);
    }
}

#[test]
fn req_input_020_controls_abort_incomplete_recordings() {
    for fail in [false, true] {
        let mut app = app();
        let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
        recorder.start_with_loads();
        let token = recorder.loads().request("city");
        if fail {
            recorder.loads().fail(&token, "load failed");
            assert!(!recorder.is_recording());
        }
        let incomplete = recorder.stop();
        assert!(InputRecording::from_json(&incomplete.to_json()).is_err());
        let mut player = app.world_mut().resource_mut::<InputPlayer>();
        player.play_with_loads(incomplete);
        assert!(!player.is_playing());
        assert!(player.loads().failure().is_some());
    }
}

#[test]
fn req_input_020_controls_missing_wrong_unexpected_or_stopped() {
    for case in ["missing", "wrong", "unexpected", "stop"] {
        let mut app = app();
        let mut player = app.world_mut().resource_mut::<InputPlayer>();
        player.play_with_loads(file());
        if case != "missing" {
            let visit = player
                .loads()
                .request(if case == "wrong" { "other" } else { "town" });
            if case != "stop" {
                player.loads().ready(&visit);
            }
        }
        app.update();
        if case == "unexpected" {
            app.world_mut()
                .resource_mut::<InputPlayer>()
                .loads()
                .request("extra");
            app.update();
        }
        let mut player = app.world_mut().resource_mut::<InputPlayer>();
        if case == "stop" {
            player.stop();
        }
        assert!(!player.is_playing() && !player.has_ended());
        assert_eq!(player.frames_played(), u64::from(case == "unexpected"));
        assert!(player.loads().failure().expect("reason").contains(case));
    }
}

#[test]
fn req_input_020_controls_empty_ends() {
    let mut app = app();
    let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
    recorder.start_with_loads();
    let empty = recorder.stop();
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play_with_loads(empty);
    app.update();
    assert!(app.world().resource::<InputPlayer>().has_ended());
}

#[test]
fn req_input_020_controls_focus_and_physical_release() {
    let mut app = app();
    let mut gate = InputGate::default();
    let visit = {
        let mut recorder = app.world_mut().resource_mut::<InputRecorder>();
        recorder.start_with_loads();
        recorder.loads().request("town")
    };
    gate.admit(app.world_mut(), WindowReport::Focused(false));
    app.update();
    assert!(!gate.admit(app.world_mut(), key(KeyCode::Space, true)));
    gate.admit(app.world_mut(), WindowReport::Focused(true));
    gate.admit(app.world_mut(), key(KeyCode::W, true));
    app.update();
    app.world_mut()
        .resource_mut::<InputRecorder>()
        .loads()
        .ready(&visit);
    assert!(!gate.admit(app.world_mut(), WindowReport::RawMotion { x: 5., y: 2. }));
    gate.admit(app.world_mut(), key(KeyCode::W, true));
    gate.admit(app.world_mut(), key(KeyCode::W, false));
    gate.admit(app.world_mut(), key(KeyCode::Space, true));
    app.update();
    let recorded = app.world_mut().resource_mut::<InputRecorder>().stop();
    assert_eq!(recorded.reports(0), [key(KeyCode::Space, true)]);
    app.update();
    assert!(!app.world().resource::<Keyboard>().pressed(KeyCode::Space));
    assert_eq!(
        app.world().resource::<Time>().delta(),
        Duration::from_millis(12)
    );
}

#[test]
fn req_input_020_controls_stale_token_and_first_ordinary_frame() {
    let mut app = app();
    let old = {
        let mut player = app.world_mut().resource_mut::<InputPlayer>();
        player.play_with_loads(file());
        player.loads().request("town")
    };
    app.update();
    let new = {
        let mut player = app.world_mut().resource_mut::<InputPlayer>();
        player.stop();
        player.play_with_loads(file());
        let next = player.loads().request("town");
        player.loads().ready(&old);
        next
    };
    app.update();
    assert_eq!(app.world().resource::<InputPlayer>().frames_played(), 0);
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .loads()
        .ready(&new);
    app.update();
    app.update();
    {
        let mut player = app.world_mut().resource_mut::<InputPlayer>();
        let token = player.loads().request("town");
        player.loads().ready(&token);
    }
    app.update();
    app.update();
    assert!(app.world().resource::<InputPlayer>().has_ended());
    InputGate::default().admit(app.world_mut(), key(KeyCode::W, true));
    app.update();
    assert!(app.world().resource::<Keyboard>().just_pressed(KeyCode::W));
}

#[test]
fn req_input_020_controls_release_before_live_input() {
    let recording = InputRecording::from_json(
        r#"{"version":2,"waits":[],"step_nanos":10000000,
        "frame_count":1,"frames":[{"frame":0,"input":[{"key":{"key":"W","pressed":true}}]}]}"#,
    )
    .expect("one step");
    let mut app = app();
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play_with_loads(recording);
    app.update();
    assert!(app.world().resource::<Keyboard>().pressed(KeyCode::W));
    InputGate::default().admit(app.world_mut(), key(KeyCode::W, true));
    app.update();
    let keyboard = app.world().resource::<Keyboard>();
    assert!(keyboard.just_released(KeyCode::W));
    assert!(keyboard.just_pressed(KeyCode::W) && keyboard.pressed(KeyCode::W));
    app.update();
    assert!(!app.world().resource::<Keyboard>().just_released(KeyCode::W));
}

#[test]
fn req_input_020_controls_loading_view_gives_the_cursor_back() {
    use vibe_core::CursorGrab;
    for release in [
        vec![WindowReport::Focused(false), WindowReport::Focused(true)],
        vec![key(KeyCode::Escape, true)],
    ] {
        let mut app = app();
        let mut gate = InputGate::default();
        let world = app.world_mut();
        let mut grab = world.resource_mut::<CursorGrab>();
        grab.set_release_key(Some(KeyCode::Escape));
        assert!(grab.grab());
        let mut recorder = world.resource_mut::<InputRecorder>();
        recorder.start_with_loads();
        let visit = recorder.loads().request("camp");
        for &report in &release {
            assert!(gate.admit(app.world_mut(), report));
        }
        app.update();
        let world = app.world_mut();
        assert!(!world.resource::<CursorGrab>().is_grabbed());
        let mut recorder = world.resource_mut::<InputRecorder>();
        assert_eq!(recorder.loads().loading_input(), Some(release.as_slice()));
        recorder.loads().ready(&visit);
        let motion = WindowReport::RawMotion { x: 5., y: 2. };
        assert!(!gate.admit(world, motion));
        app.update();
        let world = app.world_mut();
        assert!(world.resource_mut::<CursorGrab>().grab());
        assert!(gate.admit(world, motion));
        app.update();
        let recording = app.world_mut().resource_mut::<InputRecorder>().stop();
        assert!(recording.reports(0).is_empty());
        assert_eq!(recording.reports(1), [motion]);
    }
}
