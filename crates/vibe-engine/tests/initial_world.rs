//! A game names in `Game` the world that it starts with (REQ-SCENE-053).
//!
//! The games have the yard of `town_pack/yard.rs` as a world: in a pack that they read
//! through a gate, or as a text scene on the disk. They open no window, and a test updates
//! them frame by frame.

mod town_pack;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use town_pack::yard::{pack, yard, Gate, THE_CELL, WALLS, YARD};
use town_pack::{names, Door, Lock, DISTANCES};
use vibe_engine::core::{App, Name};
use vibe_engine::ecs::{Commands, OptionalRes, Query, Res, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::scene::{Cell, SceneError};
use vibe_engine::{InitialSceneError, SceneSource, Scenes};

/// A scene that is not a world.
const MENU: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000a0",
    "name": "Menu",
    "entities": [
        { "id": "00000000-0000-0000-0000-0000000000a1", "name": "Button" }
    ]
}"#;

/// A game with the component types of the town and a budget of zero: one unit appears in
/// each frame. With `pack`, it reads its scenes from the pack of the yard behind `gate`.
fn game(pack: Option<&Gate>) -> Game {
    let settings = WorldLoadSettings {
        budget: Duration::ZERO,
        ..DISTANCES
    };
    let game = Game::new()
        .register_component::<Door>("Door")
        .register_component::<Lock>("Lock")
        .resource(settings);
    match pack {
        Some(gate) => game.scene_pack_from(gate.in_front_of(self::pack().reader())),
        None => game,
    }
}

/// The yard as a text scene on the disk, under a name that no other test uses. Gives its
/// path.
fn yard_file(test: &str) -> String {
    let file = std::env::temp_dir().join(format!("vibe-{}-{test}.vscene", std::process::id()));
    let text = yard().to_json().expect("the yard is written");
    std::fs::write(&file, text).expect("the scene file is written");
    file.to_str().expect("a path of text").to_owned()
}

/// What the startup systems of a game saw: for each, the initial world, whether its
/// request was waiting, and the names of the entities.
#[derive(Default)]
struct AtStart(Vec<(Option<WorldRequest>, bool, Vec<String>)>);
vibe_engine::resource!(AtStart);

fn see_at_start(worlds: Res<Worlds>, named: Query<&Name>, mut seen: ResMut<AtStart>) {
    let initial = worlds.initial();
    let waiting = initial.map(|world| matches!(worlds.state(world), WorldState::Waiting));
    let names = named.iter().map(|name| name.0.clone()).collect();
    seen.0.push((initial, waiting == Some(true), names));
}

/// The game as an app, with two startup systems that note what they see.
fn app_of(game: Game) -> App {
    let mut app = game.into_app();
    app.insert_resource(AtStart::default());
    app.add_startup_system(see_at_start);
    app.add_startup_system(see_at_start);
    app
}

fn initial(app: &App) -> Option<WorldRequest> {
    app.world().resource::<Worlds>().initial()
}

fn state(app: &App) -> WorldState {
    let world = initial(app).expect("an initial world");
    app.world().resource::<Worlds>().state(world)
}

/// Runs frames until the initial world is no longer waiting.
fn until_settled(app: &mut App) {
    let started = Instant::now();
    loop {
        app.update();
        if !matches!(state(app), WorldState::Waiting) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the world is waiting"
        );
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// Checks what the startup systems of `app` saw, and that the world opens after them.
fn assert_waiting_at_start(mut app: App) {
    app.update();
    let first = initial(&app).expect("the world is the initial request");
    let seen = &app.world().resource::<AtStart>().0;
    assert_eq!(seen.len(), 2, "two startup systems");
    for (found, waiting, names) in seen {
        assert_eq!((*found, *waiting), (Some(first), true));
        assert!(names.is_empty(), "no entity of the world: {names:?}");
    }
    until_settled(&mut app);
    assert!(state(&app).is_open());
    let names = names(&mut app);
    assert!(WALLS.iter().all(|wall| names.contains(&(*wall).to_owned())));
}

/// Criteria 1 to 3: the world named in `Game` is the first request of `Worlds`. Every
/// startup system finds it waiting and no entity of it, with a pack and without one.
#[test]
fn req_scene_053_startup_systems_find_the_world_waiting() {
    let file = yard_file("053-start");

    assert_waiting_at_start(app_of(game(Some(&Gate::default())).world(YARD)));
    assert_waiting_at_start(app_of(game(None).world(&file)));

    std::fs::remove_file(&file).expect("the scene file is removed");
    let none = app_of(game(None));
    assert_eq!(initial(&none), None, "a game that names no world");
}

/// What a game has after a frame: the names, the state of the world, its loaded cells and
/// whether it is ready.
type Frame = (Vec<String>, String, Vec<Cell>, bool);

/// The world that a startup system opens, in the game that does not name it in `Game`.
#[derive(Default)]
struct Opened(Option<WorldRequest>);
vibe_engine::resource!(Opened);

fn open_yard(mut worlds: ResMut<Worlds>, mut opened: ResMut<Opened>) {
    opened.0 = Some(worlds.open(YARD));
}

fn place_a_load_point(mut commands: Commands) {
    commands.spawn((Transform::from_xyz(3.0, 0.0, 3.0), LoadPoint));
}

/// Runs the game until its world is open and ready, and gives what it had after each
/// frame. Frames in which nothing changed are given once: how many frames a read takes
/// depends on the thread.
fn frames(app: &mut App, gate: &Gate, world: impl Fn(&App) -> WorldRequest) -> Vec<Frame> {
    let mut frames: Vec<Frame> = Vec::new();
    // A fast reader can finish in the update that starts it. Give both games
    // the same first frame before the worker can return the walls.
    gate.set(true);
    let started = Instant::now();
    loop {
        app.update();
        if frames.is_empty() {
            gate.set(false);
        }
        let request = world(app);
        let worlds = app.world().resource::<Worlds>();
        let state = format!("{:?}", worlds.state(request)).replace(|c: char| c.is_numeric(), "");
        let loaded = worlds
            .cells(request)
            .into_iter()
            .filter(|(_, s)| s.is_loaded());
        let loaded = loaded.map(|(cell, _)| cell).collect();
        let ready = worlds.is_ready(request);
        let frame = (names(app), state, loaded, ready);
        if frames.last() != Some(&frame) {
            frames.push(frame);
        }
        if ready {
            return frames;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the world is loading"
        );
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// Criterion 4: frame by frame, the game that names the world in `Game` has what the game
/// whose first startup system opens it has: the entities, the state, the cells and the
/// answer of `is_ready`. The always loaded part arrives over frames, one unit in each.
#[test]
fn req_scene_053_the_world_opens_as_if_the_first_startup_system_opened_it() {
    let gate = Gate::default();
    let mut named = game(Some(&gate)).world(YARD).into_app();
    named.add_startup_system(place_a_load_point);
    let mut by_system = game(Some(&gate)).into_app();
    by_system.insert_resource(Opened::default());
    by_system.add_startup_system(open_yard);
    by_system.add_startup_system(place_a_load_point);

    let of_named = frames(&mut named, &gate, |app| {
        initial(app).expect("the initial world")
    });
    let of_system = frames(&mut by_system, &gate, |app| {
        app.world()
            .resource::<Opened>()
            .0
            .expect("the system opened it")
    });

    assert_eq!(of_named, of_system);
    // The walls came one in each frame, before the cell.
    let counts: Vec<usize> = of_named.iter().map(|(names, ..)| names.len()).collect();
    assert!(counts.starts_with(&[0, 1, 2, 3]), "{counts:?}");
    assert_eq!(
        of_named.last().map(|frame| frame.2.clone()),
        Some(vec![THE_CELL])
    );
}

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Collect;

impl log::Log for Collect {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let mut lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
        lines.push(record.args().to_string());
    }

    fn flush(&self) {}
}

/// The lines of the log of this test program that name `what`.
fn lines_with(what: &str) -> Vec<String> {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Collect).expect("no other logger in this test program");
        log::set_max_level(log::LevelFilter::Trace);
    });
    let lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
    lines
        .iter()
        .filter(|line| line.contains(what))
        .cloned()
        .collect()
}

/// For each frame: whether a system of the game found the world failed, and the error of
/// `InitialSceneError` when there was one.
#[derive(Default)]
struct Failures(Vec<(bool, Option<Arc<SceneError>>)>);
vibe_engine::resource!(Failures);

fn see_failure(
    worlds: Res<Worlds>,
    failure: OptionalRes<InitialSceneError>,
    mut seen: ResMut<Failures>,
) {
    let initial = worlds.initial().expect("an initial world");
    let failed = worlds.state(initial).is_failed();
    let error = failure.get().map(|failure| Arc::clone(&failure.error));
    seen.0.push((failed, error));
}

/// Runs the game until its world failed and four frames more, and gives what its system
/// saw.
fn failing(game: Game) -> (App, Vec<(bool, Option<Arc<SceneError>>)>) {
    let mut app = game.into_app();
    app.insert_resource(Failures::default());
    app.add_system(see_failure);
    until_settled(&mut app);
    for _ in 0..4 {
        app.update();
    }
    let seen = std::mem::take(&mut app.world_mut().resource_mut::<Failures>().0);
    (app, seen)
}

/// Checks that the world of `game`, of the name `name`, fails as criterion 5 has it.
fn assert_fails_once(game: Game, name: &str) {
    let (mut app, seen) = failing(game);
    let first = seen.iter().position(|(failed, _)| *failed);
    let first = first.expect("a failed frame");
    let before = seen[..first].iter().all(|(_, error)| error.is_none());
    assert!(before, "{name}: no error before the failure");
    let WorldState::Failed(error) = state(&app) else {
        panic!("{name}: the world did not fail");
    };
    for (failed, found) in &seen[first..] {
        assert!(*failed);
        let found = found.as_ref().expect("the resource");
        assert!(Arc::ptr_eq(found, &error), "{name}: the same error");
    }
    let lines = lines_with(&format!("'{name}' is not opened"));
    assert_eq!(lines.len(), 1, "{name}: written once: {lines:?}");
    assert_eq!(names(&mut app), [] as [&str; 0]);
}

/// Criterion 5: a world that cannot be opened makes the request failed, and in that frame,
/// before the systems of the game, the engine inserts `InitialSceneError` with the same
/// error. It is written to the log once, and nothing of the world is there.
#[test]
fn req_scene_053_a_world_that_fails_is_the_initial_scene_error() {
    lines_with("");
    let missing = "worlds/053-not-in-the-pack.vscene";
    let text = std::env::temp_dir().join("053-not-a-file.vscene");

    assert_fails_once(game(Some(&Gate::default())).world(missing), missing);
    let name = text.display().to_string();
    assert_fails_once(game(None).world(&text), &name);
}

/// The initial scene and the initial world of a game, after its first frame.
fn started(game: Game) -> (Option<SceneRequest>, Option<WorldRequest>) {
    let mut app = game.into_app();
    app.update();
    let scene = app.world().resource::<Scenes>().initial();
    (scene, initial(&app))
}

/// Criterion 6: the last of the scene and the world that a game names is what it starts
/// with. A game that starts with a world has no initial scene.
#[test]
fn req_scene_053_the_last_scene_or_world_named_is_the_start() {
    let (scene, world) = started(game(None).scene_embedded(MENU).world(YARD));
    assert_eq!((scene, world.is_some()), (None, true));
    let (scene, world) = started(game(None).world(YARD).scene_embedded(MENU));
    assert_eq!((scene.is_some(), world), (true, None));
    let file = PathBuf::from("menu.vscene");
    let (scene, world) = started(game(None).world(YARD).scene(file).world(YARD));
    assert_eq!((scene, world.is_some()), (None, true));
}

/// What the systems of the game in criterion 8 do: close the world, or change the scene.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Close,
    ChangeScene,
}

/// What to do, and whether it was done.
struct Plan(Then, bool);
vibe_engine::resource!(Plan);

fn then(mut plan: ResMut<Plan>, mut worlds: ResMut<Worlds>, mut scenes: ResMut<Scenes>) {
    let initial = worlds.initial().expect("an initial world");
    if plan.1 || !worlds.state(initial).is_open() {
        return;
    }
    plan.1 = true;
    match plan.0 {
        Then::Close => worlds.close(initial),
        Then::ChangeScene => {
            scenes.change_to(SceneSource::Embedded(MENU));
        }
    }
}

/// Criterion 8: a system closes the world that the game started with, as any world. A
/// change of scene does not close it.
#[test]
fn req_scene_053_a_system_closes_the_world_and_a_change_of_scene_does_not() {
    for plan in [Then::Close, Then::ChangeScene] {
        let mut app = game(Some(&Gate::default())).world(YARD).into_app();
        app.insert_resource(Plan(plan, false));
        app.add_system(then);
        until_settled(&mut app);
        for _ in 0..3 {
            app.update();
        }
        let names = names(&mut app);
        if plan == Then::Close {
            assert!(matches!(state(&app), WorldState::Closed));
            assert_eq!(names, [] as [&str; 0]);
        } else {
            assert!(state(&app).is_open());
            assert!(names.contains(&"Button".to_owned()), "{names:?}");
            assert!(names.contains(&WALLS[0].to_owned()), "{names:?}");
        }
    }
}
