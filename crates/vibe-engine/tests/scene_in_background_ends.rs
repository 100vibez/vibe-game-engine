//! How a scene that is loaded in the background ends when it does not end loaded
//! (REQ-SCENE-044): it fails, it is removed while it loads, or the game changes to another
//! scene. And the scenes that have no thread, and the budget that such a scene shares with
//! the parts of a world.
//!
//! The games have the camp of `town_pack/camp.rs` in a pack that they read through a gate.

mod town_pack;

use std::path::Path;
use std::sync::{Mutex, Once};
use std::time::Duration;

use town_pack::camp::{after_units, camp, game, load, state, until_settled, CAMP, UNITS};
use town_pack::yard::{self, state as state_of_world, until_more, Gate, AT_ONCE, YARD};
use town_pack::{
    game_reading, id, load_point, names, open, point, scene, sources, worlds, Pack, DISTANCES, MENU,
};
use vibe_engine::assets::AssetReader;
use vibe_engine::core::{App, Name};
use vibe_engine::prelude::*;
use vibe_engine::scene::{EntityIdMap, SceneError};

/// Every line that was written to the log, with its level.
static LINES: Mutex<Vec<(log::Level, String)>> = Mutex::new(Vec::new());

struct Collect;

impl log::Log for Collect {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let mut lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
        lines.push((record.level(), record.args().to_string()));
    }

    fn flush(&self) {}
}

/// Sends the log of this test program to `LINES`.
fn collect_the_log() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Collect).expect("no other logger in this test program");
        log::set_max_level(log::LevelFilter::Trace);
    });
}

/// The errors of the log that name `what`.
fn errors_with(what: &str) -> Vec<String> {
    let lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
    let errors = lines
        .iter()
        .filter(|(level, _)| *level == log::Level::Error);
    let named = errors.filter(|(_, line)| line.contains(what));
    named.map(|(_, line)| line.clone()).collect()
}

fn in_background(app: &mut App, scene: SceneSource) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.load_in_background(scene)
}

/// Runs some frames, with time for the thread between them.
fn frames(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Criterion 9: a scene that the pack does not have fails the request. The error is in
/// the state, and is written to the log once, as an error. Nothing is in the world.
#[test]
fn req_scene_044_a_scene_that_cannot_be_read_fails_the_request() {
    collect_the_log();
    let (mut app, _) = game(AT_ONCE);
    let missing = "levels/nowhere.vscene";
    let request = in_background(&mut app, SceneSource::File(missing.into()));

    let SceneState::Failed(error) = until_settled(&mut app, request) else {
        panic!("the scene is {:?}", state(&app, request));
    };
    assert!(
        matches!(&*error, SceneError::FromPack { scene, .. } if scene == missing),
        "{error:?}"
    );
    frames(&mut app, 5);
    assert!(state(&app, request).is_failed());
    assert_eq!(names(&mut app), [] as [&str; 0]);
    let lines = errors_with(missing);
    assert_eq!(lines.len(), 1, "the failure is written once: {lines:?}");
    assert!(
        lines[0].starts_with("The scene is not loaded: "),
        "{lines:?}"
    );

    // The thread goes on: the camp is loaded after it.
    let camp = load(&mut app);
    assert!(until_settled(&mut app, camp).is_loaded());
    assert_eq!(names(&mut app), after_units(5));
}

/// Criterion 9: a unit that cannot be spawned fails the request, and the units that
/// appeared are removed. The world is as it was before the request: the entity of the
/// game is there, and the ambient light of the scene is not a resource.
#[test]
fn req_scene_044_a_unit_that_cannot_be_spawned_fails_the_request() {
    let (mut app, _) = game(Duration::ZERO);
    let camp = load(&mut app);
    assert_eq!(until_more(&mut app, 0), after_units(1));
    app.update();
    assert_eq!(names(&mut app), after_units(2));
    // The chest of the third unit has this id.
    let mine = app.world_mut().spawn(Name::new("Mine"));
    let mut ids = app.world_mut().resource_mut::<EntityIdMap>();
    ids.insert(id(25), mine);

    app.update();

    let SceneState::Failed(error) = state(&app, camp) else {
        panic!("the camp is {:?}", state(&app, camp));
    };
    assert!(matches!(&*error, SceneError::IdInWorld { .. }), "{error:?}");
    for _ in 0..5 {
        assert_eq!(names(&mut app), ["Mine"]);
        assert!(!app.world().contains_resource::<AmbientLight>());
        assert!(state(&app, camp).is_failed());
        app.update();
    }
}

/// Criteria 2 and 9: the scene is checked on the thread, as `Scenes::load` checks it before
/// it spawns. A scene whose bed is under an entity that the scene does not have fails the
/// request with that error, though the running world has an entity with that id, and no
/// unit of it ever appears.
#[test]
fn req_scene_044_a_scene_that_is_not_valid_fails_before_a_unit_appears() {
    let pack = town_pack::camp::pack();
    let mut wrong = pack.open().scene(CAMP).expect("the camp is in the pack");
    let bed = wrong
        .entities
        .iter_mut()
        .find(|entity| entity.name == "Bed");
    bed.expect("the bed").parent = Some(id(99));
    let (inner, wrong) = (pack.reader(), wrong.to_bytes().expect("the bytes"));
    let reader = AssetReader::new(move |file: &Path| {
        if file == Path::new(CAMP) {
            return Ok(wrong.clone());
        }
        inner.read(file)
    });
    let slow = WorldLoadSettings {
        budget: Duration::ZERO,
        ..DISTANCES
    };
    let mut app = game_reading(reader, slow);
    let mine = app.world_mut().spawn(Name::new("Mine"));
    let mut ids = EntityIdMap::new();
    ids.insert(id(99), mine);
    app.insert_resource(ids);
    let camp = load(&mut app);

    for _ in 0..50 {
        frames(&mut app, 1);
        assert_eq!(names(&mut app), ["Mine"]);
    }
    let SceneState::Failed(error) = state(&app, camp) else {
        panic!("the camp is {:?}", state(&app, camp));
    };
    assert!(
        matches!(&*error, SceneError::DanglingParent { parent, .. } if *parent == id(99)),
        "{error:?}"
    );
}

/// Criterion 10: a scene that is removed while it is read never appears, and one that is
/// removed while its units are put loses those that appeared. The request is removed. The
/// scene can be asked for again after it.
#[test]
fn req_scene_044_a_scene_that_is_removed_while_it_loads_leaves_nothing() {
    let remove = |app: &mut App, request| {
        app.world_mut().resource_mut::<Scenes>().remove(request);
        app.update();
        assert!(matches!(state(app, request), SceneState::Removed));
        assert_eq!(names(app), [] as [&str; 0]);
    };

    // While the thread reads it.
    let (mut app, gate) = game(Duration::ZERO);
    app.update();
    gate.set(true);
    let camp = load(&mut app);
    app.update();
    assert!(state(&app, camp).is_loading());
    remove(&mut app, camp);
    gate.set(false);
    for _ in 0..20 {
        frames(&mut app, 1);
        assert_eq!(names(&mut app), [] as [&str; 0]);
        assert!(matches!(state(&app, camp), SceneState::Removed));
    }

    // While its units are put.
    let again = load(&mut app);
    assert_eq!(until_more(&mut app, 0), after_units(1));
    app.update();
    assert_eq!(names(&mut app), after_units(2));
    assert!(state(&app, again).is_loading());
    remove(&mut app, again);
    for _ in 0..10 {
        app.update();
        assert_eq!(names(&mut app), [] as [&str; 0]);
    }
    assert!(!app.world().contains_resource::<AmbientLight>());

    let third = load(&mut app);
    assert!(until_settled(&mut app, third).is_loaded());
    assert_eq!(names(&mut app), after_units(5));
}

/// Criterion 10: a change of scene drops a scene that is loading in the background, with
/// the scenes that are loaded. No unit of it appears after the change.
#[test]
fn req_scene_044_a_change_of_scene_drops_a_scene_that_is_loading() {
    let (mut app, _) = game(Duration::ZERO);
    let camp = load(&mut app);
    assert_eq!(until_more(&mut app, 0), after_units(1));
    app.update();
    assert_eq!(names(&mut app), after_units(2));

    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let menu = scenes.change_to(SceneSource::File(MENU.into()));
    for _ in 0..10 {
        app.update();
        assert_eq!(names(&mut app), ["Title"]);
        assert!(matches!(state(&app, camp), SceneState::Removed));
        assert!(state(&app, menu).is_loaded());
    }
    assert_eq!(app.world().resource::<Scenes>().loaded(), [menu]);
}

/// Criterion 11: a scene from a document is not in the pack, and a game without a pack
/// has no thread for a scene. Such a request is done as `Scenes::load` does it: the scene
/// is in the world before the systems of the next frame run, whatever the budget, and the
/// request is never loading.
#[test]
fn req_scene_044_a_scene_without_a_thread_is_loaded_in_one_frame() {
    let hut = || {
        let entities = (1..=4).map(|number| point(40 + number, "Stool", 0.0, 0.0));
        SceneSource::Document(scene("Hut", entities.collect()))
    };
    let (with_pack, _) = game(Duration::ZERO);
    let without_pack = Game::new()
        .resource(WorldLoadSettings {
            budget: Duration::ZERO,
            ..DISTANCES
        })
        .into_app();
    let is_loaded_in_one_frame = |mut app: App| {
        let request = in_background(&mut app, hut());
        assert!(matches!(state(&app, request), SceneState::Waiting));
        app.update();
        assert!(state(&app, request).is_loaded());
        assert_eq!(names(&mut app), ["Stool"; 4]);
    };
    is_loaded_in_one_frame(with_pack);
    is_loaded_in_one_frame(without_pack);

    // A scene with a path, in a game without a pack, is read from its text file.
    let mut app = Game::new().into_app();
    let request = in_background(&mut app, SceneSource::File("no/such/file.vscene".into()));
    app.update();
    let SceneState::Failed(error) = state(&app, request) else {
        panic!("the scene is {:?}", state(&app, request));
    };
    assert!(matches!(&*error, SceneError::Io(_)), "{error:?}");
}

/// A scene with one entity, whose id no entity of the yard or of the camp has.
const HUT: &str = "levels/hut.vscene";

/// A game whose pack has the yard as a world, and the camp and the hut as scenes.
fn game_with_a_world(budget: Duration) -> (App, Gate) {
    let hut = scene("Hut", vec![point(51, "Hut", 0.0, 0.0)]);
    let from = sources(vec![(CAMP, camp()), (HUT, hut), (YARD, yard::yard())]);
    let pack = Pack::build(&[CAMP, HUT], worlds(&[YARD]), &from).expect("the pack is built");
    let gate = Gate::default();
    let settings = WorldLoadSettings {
        budget,
        ..DISTANCES
    };
    (
        game_reading(gate.in_front_of(pack.reader()), settings),
        gate,
    )
}

/// Asks for a scene that the pack does not have, runs a frame so that the thread has
/// every request, opens the gate, and waits until the thread starts to read that scene.
/// The thread reads in the order of the requests, so it has then given on everything
/// that was asked for before. The gate is closed again.
fn read_what_was_asked_for(app: &mut App, gate: &Gate, last: &str) {
    in_background(app, SceneSource::File(last.into()));
    app.update();
    gate.set(false);
    let reads_the_last = || gate.reads().iter().any(|(name, _)| name == last);
    for _ in 0..10_000 {
        if reads_the_last() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(reads_the_last());
    gate.set(true);
}

/// Runs frames until `done`, and gives the names of what appeared in each frame in which
/// something appeared, sorted.
fn as_they_appear(app: &mut App, done: impl Fn(&App) -> bool) -> Vec<Vec<String>> {
    let mut before = names(app);
    let mut appeared = Vec::new();
    for _ in 0..50_000 {
        app.update();
        let now = names(app);
        let new = now.iter().filter(|name| !before.contains(name));
        let new: Vec<String> = new.cloned().collect();
        if !new.is_empty() {
            appeared.push(new);
        }
        before = now;
        if done(app) {
            return appeared;
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    panic!("still loading: {appeared:?}");
}

fn sorted(units: &[&[&str]]) -> Vec<Vec<String>> {
    let sorted = |unit: &&[&str]| {
        let mut unit: Vec<String> = unit.iter().map(|name| (*name).to_owned()).collect();
        unit.sort();
        unit
    };
    units.iter().map(sorted).collect()
}

/// Criterion 3: the parts of a world and the scenes that are loaded in the background
/// share the budget. With a budget of zero, one unit of all of them appears in a frame.
/// Of what was read, the always loaded part of a world comes before a scene, and the
/// units of a cell come before those of a scene.
#[test]
fn req_scene_044_a_scene_shares_the_budget_with_the_parts_of_a_world() {
    let (mut app, gate) = game_with_a_world(Duration::ZERO);
    app.update();
    gate.set(true);
    load_point(&mut app, 3.0, 3.0);
    let yard = open(&mut app, YARD);
    app.update();
    let hut = in_background(&mut app, SceneSource::File(HUT.into()));
    // The thread has read the world and the hut, in this order, before a frame takes them.
    read_what_was_asked_for(&mut app, &gate, "levels/first-mark.vscene");

    let first = as_they_appear(&mut app, |app| state(app, hut).is_loaded());

    let walls_and_hut: [&[&str]; 4] = [&["Wall A"], &["Wall B"], &["Wall C"], &["Hut"]];
    assert_eq!(first, sorted(&walls_and_hut));
    // The world is open, and its cell waits at the gate. The camp is asked for after it.
    assert!(state_of_world(&app, yard).is_open());
    let camp = load(&mut app);
    read_what_was_asked_for(&mut app, &gate, "levels/second-mark.vscene");

    let ready = |app: &App| app.world().resource::<Worlds>().is_ready(yard);
    let then = as_they_appear(&mut app, |app| ready(app) && state(app, camp).is_loaded());

    let cell: [&[&str]; 5] = [
        &["One"],
        &["Two"],
        &["Leaf", "Three", "Twig"],
        &["Four"],
        &["Five"],
    ];
    let cell_and_camp: Vec<&[&str]> = cell.into_iter().chain(UNITS).collect();
    assert_eq!(then, sorted(&cell_and_camp));
}

#[test]
fn req_scene_054_one_error_per_refused_reload() {
    collect_the_log();
    let (mut app, gate) = game(AT_ONCE);
    let camp = load(&mut app);
    assert!(until_settled(&mut app, camp).is_loaded());
    let before = gate.reads().len();
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    assert!(scenes.remove_gradually(camp));
    let refused = scenes.load_in_background(SceneSource::File(CAMP.into()));
    frames(&mut app, 3);
    assert!(state(&app, refused).is_failed());
    assert_eq!(gate.reads().len(), before);
    assert_eq!(errors_with("camp.vscene' is being removed").len(), 1);
}

#[test]
fn req_scene_054_gradual_removal_refuses_a_background_read_without_cancelling_it() {
    let (mut app, gate) = game(AT_ONCE);
    gate.set(true);
    let camp = load(&mut app);
    app.update();
    assert!(matches!(state(&app, camp), SceneState::Loading));
    let accepted = app
        .world_mut()
        .resource_mut::<Scenes>()
        .remove_gradually(camp);
    gate.set(false);
    assert!(!accepted);
    assert!(until_settled(&mut app, camp).is_loaded());
    assert_eq!(names(&mut app), after_units(5));
}
