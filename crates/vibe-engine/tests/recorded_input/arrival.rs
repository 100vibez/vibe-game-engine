//! REQ-INPUT-020. Two visits to one level, with the read and the last part
//! controlled separately. Neither loading time nor live input belongs to a step.
use super::{game, state, town_pack};
use std::time::Duration;
use vibe_engine::core::{InputGate, WindowReport};
use vibe_engine::ecs::{EventReader, Query, Res, ResMut, With};
use vibe_engine::input::{InputLoads, InputVisit};
use vibe_engine::prelude::*;

#[derive(Default)]
struct Counts {
    updates: u32,
    fixed: u32,
    starts: u32,
    jumps: u32,
    landings: u32,
    resized: u32,
    input: Vec<(u32, WindowReport)>,
}
vibe_engine::resource!(Counts);
struct Jumper;
vibe_engine::component!(Jumper);

fn update(mut counts: ResMut<Counts>, mut reports: EventReader<WindowReport>) {
    counts.updates += 1;
    let step = counts.fixed;
    for report in reports.read() {
        if report.is_input() {
            counts.input.push((step, *report));
        } else {
            counts.resized += 1;
        }
    }
}

fn tick(
    mut counts: ResMut<Counts>,
    keys: Res<Keyboard>,
    time: Res<Time>,
    mut actors: Query<(&mut Transform, &mut Velocity), With<Jumper>>,
) {
    counts.fixed += 1;
    if keys.just_pressed(KeyCode::Enter) {
        counts.starts += 1;
    }
    for (mut pose, mut speed) in actors.iter_mut() {
        if keys.just_pressed(KeyCode::Space) {
            counts.jumps += 1;
            speed.linear.y = 2.;
        }
        let dt = time.delta_secs();
        speed.linear.y -= 10. * dt;
        let y = pose.position.y + speed.linear.y * dt;
        if pose.position.y > 0. && y <= 0. {
            counts.landings += 1;
        }
        pose.position.y = y.max(0.);
        if y <= 0. {
            speed.linear.y = 0.;
        }
    }
}

fn loads<R>(app: &mut App, playing: bool, action: impl FnOnce(&mut InputLoads) -> R) -> R {
    if playing {
        action(app.world_mut().resource_mut::<InputPlayer>().loads())
    } else {
        action(app.world_mut().resource_mut::<InputRecorder>().loads())
    }
}

fn wait(app: &mut App, playing: bool, delay: u32, previous: Option<&InputVisit>) -> InputVisit {
    let token = loads(app, playing, |l| l.request("level"));
    let step = app.world().resource::<Counts>().fixed;
    let elapsed = app.world().resource::<Time>().elapsed();
    let before = state(app);
    for _ in 0..delay {
        app.world_mut().send_event(WindowReport::Resized {
            width: 128,
            height: 72,
        });
        InputGate::default().admit(app.world_mut(), key(KeyCode::W, true));
        if let Some(old) = previous {
            loads(app, playing, |l| l.ready(old));
        }
        app.update();
        let time = app.world().resource::<Time>();
        assert_eq!(time.delta(), Duration::ZERO);
        assert_eq!(time.elapsed(), elapsed);
        assert_eq!(state(app), before);
        assert_eq!(app.world().resource::<Counts>().fixed, step);
        assert!(!app.world().resource::<Keyboard>().pressed(KeyCode::W));
        if playing {
            let player = app.world().resource::<InputPlayer>();
            assert!(player.is_playing() && !player.has_ended());
            assert_eq!(player.frames_played(), u64::from(step));
            assert_eq!(player.frame_count(), 42);
        }
    }
    loads(app, playing, |l| l.ready(&token));
    token
}

fn key(key: KeyCode, pressed: bool) -> WindowReport {
    WindowReport::Key { key, pressed }
}

#[derive(Debug, PartialEq, Default)]
struct Trace {
    order: Vec<Entity>,
    poses: Vec<Vec<u32>>,
}

fn run(delay: u32, recording: Option<InputRecording>) -> (Trace, InputRecording) {
    let mut app = game();
    // Every run starts with a window size. Its first report installs PendingResize.
    app.world_mut().send_event(WindowReport::Resized {
        width: 640,
        height: 480,
    });
    app.insert_resource(Counts::default());
    app.add_system(update);
    app.add_system_in(Phase::FixedStep, tick);
    let playing = recording.is_some();
    if let Some(file) = recording.clone() {
        app.world_mut()
            .resource_mut::<InputPlayer>()
            .play_with_loads(file);
    } else {
        app.world_mut()
            .resource_mut::<InputRecorder>()
            .start_with_loads();
    }
    let mut trace = Trace::default();
    let first = wait(&mut app, playing, delay, None);
    step(&mut app, playing, 0, Some(key(KeyCode::Enter, true)));
    assert_eq!(app.world().resource::<Counts>().starts, 1);
    wait(&mut app, playing, delay, Some(&first));
    trace.order.push(app.world_mut().spawn(Name::new("Ground")));
    let hero = app
        .world_mut()
        .spawn((Jumper, Transform::default(), Velocity::default()));
    trace.order.push(hero);
    for n in 1..42 {
        step(
            &mut app,
            playing,
            n,
            (n <= 2).then_some(key(KeyCode::Space, n == 1)),
        );
        let mut bits = state(&mut app);
        let pose = app.world().get::<Transform>(hero).expect("hero");
        let speed = app.world().get::<Velocity>(hero).expect("hero");
        if n == 1 {
            assert!(pose.position.y > 0. && speed.linear.y > 0.);
        }
        bits.extend([pose.position.y.to_bits(), speed.linear.y.to_bits()]);
        trace.poses.push(bits);
    }
    check_counts(app.world().resource::<Counts>(), delay);
    let file = recording.unwrap_or_else(|| app.world_mut().resource_mut::<InputRecorder>().stop());
    (trace, file)
}

fn check_counts(counts: &Counts, delay: u32) {
    assert_eq!((counts.starts, counts.jumps, counts.landings), (1, 1, 1));
    assert_eq!(counts.updates, 42 + 2 * delay);
    assert_eq!(counts.resized, 1 + 2 * delay);
    assert_eq!(
        counts.input,
        [
            (1, key(KeyCode::Enter, true)),
            (2, key(KeyCode::Space, true)),
            (3, key(KeyCode::Space, false))
        ]
    );
}

fn step(app: &mut App, playing: bool, n: u32, report: Option<WindowReport>) {
    if !playing {
        if let Some(report) = report {
            InputGate::default().admit(app.world_mut(), report);
        }
    }
    app.update();
    assert_eq!(app.world().resource::<Counts>().fixed, n + 1);
    let time = app.world().resource::<Time>();
    let dt = Duration::from_secs(1) / 60;
    assert_eq!(time.delta(), dt);
    assert_eq!(time.elapsed(), dt * (n + 1));
    if playing {
        let player = app.world().resource::<InputPlayer>();
        assert_eq!(player.frames_played(), u64::from(n + 1));
        assert_eq!(player.has_ended(), n == 41);
    }
}

#[test]
fn req_input_020_arrival() {
    let (expected, original) = run(0, None);
    for delay in [0, 1, 17] {
        let (actual, file) = run(delay, None);
        assert_eq!(actual, expected);
        assert_eq!(file.to_json(), original.to_json());
        for playback in [0, 1, 17] {
            let read = InputRecording::from_json(&file.to_json()).expect("complete");
            let played = run(playback, Some(read)).0;
            assert_eq!(played.order, expected.order);
            assert_eq!(played.poses, expected.poses);
        }
    }
}

#[test]
fn req_input_020_arrival_a_real_change_waits_for_the_last_unit() {
    use town_pack::camp::{game, state, CAMP};
    let (mut app, gate) = game(Duration::ZERO);
    gate.set(true);
    app.world_mut()
        .resource_mut::<InputRecorder>()
        .start_with_loads();
    let token = loads(&mut app, false, |l| l.request(CAMP));
    let scene = app
        .world_mut()
        .resource_mut::<Scenes>()
        .change_to_in_background(SceneSource::File(CAMP.into()));
    for _ in 0..17 {
        app.update();
        assert_eq!(app.world().resource::<Time>().elapsed(), Duration::ZERO);
    }
    gate.set(false);
    let mut partial = false;
    for _ in 0..50000 {
        app.update();
        assert_eq!(app.world().resource::<Time>().elapsed(), Duration::ZERO);
        if state(&app, scene).is_loaded() {
            break;
        }
        partial |= !town_pack::names(&mut app).is_empty();
        std::thread::yield_now();
    }
    assert!(partial && state(&app, scene).is_loaded());
    loads(&mut app, false, |l| l.ready(&token));
    InputGate::default().admit(app.world_mut(), key(KeyCode::Space, true));
    app.update();
    assert!(app
        .world()
        .resource::<Keyboard>()
        .just_pressed(KeyCode::Space));
    let saved = app.world_mut().resource_mut::<InputRecorder>().stop();
    assert_eq!(saved.frame_count(), 1);
    assert_eq!(saved.reports(0), [key(KeyCode::Space, true)]);
}
