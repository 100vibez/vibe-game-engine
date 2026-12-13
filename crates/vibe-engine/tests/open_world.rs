//! A running game opens a world and closes it (REQ-SCENE-037).
//!
//! The games have the town of `town_pack` as a world, in a pack or as a text scene. They
//! are put together with `Game::into_app`, which opens no window, and run frame by frame.

mod both_ways;
mod town_pack;

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Mutex, Once};

use both_ways::{engine_writers, seen, text, Seen, Writer};
use town_pack::{
    game, game_with, id, load_point, loaded, names, open, registry, run, sources, town, worlds,
    Door, Pack, DISTANCES, HOUSE_CELL, MENU, MILL_CELL, TOWN, TREE_CELL,
};
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetReader, AssetRoot};
use vibe_engine::core::App;
use vibe_engine::ecs::{Commands, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::scene::{SceneError, SceneSources};
use vibe_engine::PackedSceneError;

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

/// The errors of the log that have `what` in them.
fn errors_with(what: &str) -> Vec<String> {
    let lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
    let errors = lines
        .iter()
        .filter(|(level, _)| *level == log::Level::Error);
    let found = errors.filter(|(_, line)| line.contains(what));
    found.map(|(_, line)| line.clone()).collect()
}

fn state(app: &App, world: WorldRequest) -> WorldState {
    app.world().resource::<Worlds>().state(world)
}

/// A game whose load points reach every cell of the town.
fn reaching_all(pack: &Pack) -> App {
    let far = WorldLoadSettings {
        load_distance: 1000.0,
        ..DISTANCES
    };
    game_with(pack, far)
}

/// Criteria 1 and 6: a world that is asked for is open in the next frame, with its always
/// loaded part in the running world. With no load point, nothing else is there.
#[test]
fn req_scene_037_an_open_world_has_its_always_loaded_part() {
    let mut app = game();
    app.world_mut().spawn(Name::new("Made in code"));

    let town = open(&mut app, TOWN);
    assert!(matches!(state(&app, town), WorldState::Waiting));
    assert_eq!(names(&mut app), ["Made in code"]);

    run(&mut app, &[town]);
    for _ in 0..3 {
        app.update();
        let WorldState::Open(always_loaded) = state(&app, town) else {
            panic!("the town is not open: {:?}", state(&app, town));
        };
        assert_eq!(names(&mut app), ["Made in code", "Region"]);
        let region = SceneSpawner::entities(app.world(), always_loaded).expect("the spawn");
        let ids = app.world().resource::<EntityIdMap>();
        assert_eq!(region, [ids.get_entity(id(1)).expect("the region")]);
        assert_eq!(loaded(&app, town), []);
    }
    let cells = app.world().resource::<Worlds>().cells(town);
    assert_eq!(cells.len(), 3);
}

/// Criterion 1: a world that cannot be opened is failed, with the error, and written to
/// the log once. The running world is as it was.
#[test]
fn req_scene_037_a_world_that_cannot_be_opened_is_failed_and_logged_once() {
    collect_the_log();
    let mut app = game();

    // The menu was built as a scene, and the pack has no scene of the other name.
    let menu = open(&mut app, MENU);
    let none = open(&mut app, "worlds/none.vscene");
    // The same world a second time: its entities have the ids of the first.
    let town = open(&mut app, TOWN);
    let again = open(&mut app, TOWN);
    run(&mut app, &[menu, none, town, again]);
    for _ in 0..3 {
        app.update();
    }

    assert!(state(&app, town).is_open());
    for (request, name) in [(menu, MENU), (none, "worlds/none.vscene")] {
        let WorldState::Failed(error) = state(&app, request) else {
            panic!("'{name}' is open");
        };
        let SceneError::FromPack { scene, error, .. } = &*error else {
            panic!("{error:?}");
        };
        assert_eq!(scene, name);
        assert!(error.downcast_ref::<PackedSceneError>().is_some());
        let logged = errors_with(&format!("The world '{name}' is not opened"));
        assert_eq!(logged.len(), 1, "{logged:?}");
    }
    let WorldState::Failed(error) = state(&app, again) else {
        panic!("the town is open twice");
    };
    assert!(matches!(&*error, SceneError::IdInWorld { .. }), "{error:?}");
    assert_eq!(names(&mut app), ["Region"]);

    // Closing a world that is not open changes nothing.
    app.world_mut().resource_mut::<Worlds>().close(menu);
    app.update();
    assert!(state(&app, menu).is_failed());
    assert_eq!(names(&mut app), ["Region"]);
}

/// The town under another name, in a pack whose cell of the house is not a runtime scene
/// and whose cell of the tree is missing.
fn damaged(name: &'static str) -> Pack {
    let good = Pack::build(&[], worlds(&[name]), &sources(vec![(name, town())])).expect("built");
    let inner = good.reader();
    let house = format!("{name}/cells/0/0_0.vscene");
    let tree = format!("{name}/cells/0/-2_-1.vscene");
    let reader = AssetReader::new(move |file: &Path| {
        if file == Path::new(&house) {
            return Ok(b"this is no scene".to_vec());
        }
        inner.read(file)
    });
    let names = good.report.pack.names.iter();
    let names: Vec<&String> = names.filter(|known| **known != tree).collect();
    assert_eq!(names.len() + 1, good.report.pack.names.len());
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(&AssetRoot::new(""), &reader, &names, &mut pack, &mut index).expect("written");
    Pack {
        report: good.report,
        pack: pack.into_inner(),
        index,
    }
}

/// Criterion 11: a cell that cannot be read, and one whose bytes are not valid, are failed
/// and written to the log once. The world stays open and the other cells are loaded.
#[test]
fn req_scene_037_a_cell_that_cannot_be_read_is_failed_and_the_world_stays_open() {
    collect_the_log();
    let name = "worlds/broken.vscene";
    let mut app = reaching_all(&damaged(name));
    let broken = open(&mut app, name);
    load_point(&mut app, 0.0, 0.0);

    run(&mut app, &[broken]);
    for _ in 0..4 {
        app.update();
    }

    assert!(state(&app, broken).is_open());
    assert_eq!(loaded(&app, broken), [MILL_CELL]);
    assert_eq!(names(&mut app), ["Mill", "Region"]);
    let worlds = app.world().resource::<Worlds>();
    for (cell, what) in [(TREE_CELL, "Read"), (HOUSE_CELL, "Scene")] {
        let CellState::Failed(error) = worlds.cell(broken, cell) else {
            panic!("the cell {cell:?} is not failed");
        };
        let SceneError::FromPack { scene, error, .. } = &*error else {
            panic!("{error:?}");
        };
        assert_eq!(scene, name);
        let error = error.downcast_ref::<PackedSceneError>().expect("of a pack");
        let is_what = match error {
            PackedSceneError::Read { .. } => what == "Read",
            PackedSceneError::Scene { .. } => what == "Scene",
            _ => false,
        };
        assert!(is_what, "{error:?}");
    }
    let logged = errors_with("of the world 'worlds/broken.vscene' is not loaded");
    assert_eq!(logged.len(), 2, "{logged:?}");
    assert!(logged[0].contains("level 0, x -2, z -1") || logged[1].contains("level 0, x -2, z -1"));
}

/// What a world has of the entities of some spawns, by their ids. The children of an
/// entity are sorted: the children that came with different cells are in the order in
/// which the cells were loaded, not in that of the text scene.
fn by_id(
    world: &World,
    spawns: &[SceneHandle],
    writers: &[(&str, Writer)],
) -> BTreeMap<Uuid, Seen> {
    let all = spawns.iter().flat_map(|spawn| seen(world, *spawn, writers));
    let sorted = all.map(|mut entity| {
        entity.children.0.sort_unstable();
        entity.children.1.sort_unstable();
        (entity.id, entity)
    });
    sorted.collect()
}

/// Criterion 12: with every cell loaded, the running world has the entities and the
/// components of the text scene that is spawned whole.
#[test]
fn req_scene_037_with_every_cell_loaded_the_world_is_the_text_scene() {
    let mut writers = engine_writers();
    writers.push(("Door", text::<Door>));
    let mut whole = World::new();
    whole.insert_resource(sources(vec![]));
    let spawned = SceneSpawner::spawn_with(&mut whole, &town(), &registry());
    let (of_text, warnings) = spawned.expect("the text scene spawns");
    assert_eq!(warnings, []);

    let mut app = reaching_all(&Pack::of_town());
    let world = open(&mut app, TOWN);
    load_point(&mut app, 0.0, 0.0);
    run(&mut app, &[world]);

    let WorldState::Open(always_loaded) = state(&app, world) else {
        panic!("the town is not open");
    };
    let mut spawns = vec![always_loaded];
    for (cell, state) in app.world().resource::<Worlds>().cells(world) {
        let CellState::Loaded(spawn) = state else {
            panic!("the cell {cell:?} is not loaded");
        };
        spawns.push(spawn);
    }
    assert_eq!(spawns.len(), 4);
    let in_game = by_id(app.world(), &spawns, &writers);
    let in_text = by_id(&whole, &[of_text], &writers);
    assert_eq!(in_text.len(), 7);
    assert_eq!(in_game, in_text);
}

/// Criterion 13: closing a world removes its always loaded part and every loaded cell,
/// and leaves what the game made. The world can be opened again.
#[test]
fn req_scene_037_closing_a_world_removes_all_of_it() {
    let mut app = reaching_all(&Pack::of_town());
    app.world_mut().spawn(Name::new("Made in code"));
    let town = open(&mut app, TOWN);
    load_point(&mut app, 0.0, 0.0);
    run(&mut app, &[town]);
    assert_eq!(names(&mut app).len(), 8);
    assert_eq!(app.world().resource::<EntityIdMap>().len(), 7);

    app.world_mut().resource_mut::<Worlds>().close(town);
    assert!(state(&app, town).is_open());
    app.update();

    assert!(matches!(state(&app, town), WorldState::Closed));
    assert_eq!(names(&mut app), ["Made in code"]);
    assert!(app.world().resource::<EntityIdMap>().is_empty());
    assert!(app.world().resource::<Worlds>().cells(town).is_empty());

    let again = open(&mut app, TOWN);
    run(&mut app, &[again]);
    assert!(state(&app, again).is_open());
    assert_eq!(loaded(&app, again).len(), 3);
    assert_eq!(names(&mut app).len(), 8);
}

/// The request that the system of the game made.
#[derive(Default)]
struct Asked(Option<WorldRequest>);
vibe_engine::resource!(Asked);

/// The path that the game names its world by.
struct WorldPath(String);
vibe_engine::resource!(WorldPath);

/// The system of a game: it opens the world and makes a load point at the house.
fn start(
    path: Res<WorldPath>,
    mut worlds: ResMut<Worlds>,
    mut asked: ResMut<Asked>,
    mut commands: Commands,
) {
    asked.0 = Some(worlds.open(path.0.as_str()));
    commands.spawn((Transform::from_xyz(5.0, 0.0, 5.0), LoadPoint));
}

/// Runs the game of [`start`] for some frames, and gives its world.
fn play(game: Game, path: &str) -> (App, WorldRequest) {
    let game = game.register_component::<Door>("Door").resource(DISTANCES);
    let mut app = game.into_app();
    app.insert_resource(WorldPath(path.to_owned()));
    app.insert_resource(Asked::default());
    app.insert_resource::<SceneSources>(sources(vec![]));
    app.add_startup_system(start);
    app.update();
    let asked = app.world().resource::<Asked>().0;
    let asked = asked.expect("the system ran");
    run(&mut app, &[asked]);
    (app, asked)
}

/// Criterion 14: the same game with and without a pack. Without one, the world is opened
/// from its text scene: all of it is in the running world, it has no cells, and the load
/// point changes nothing.
#[test]
fn req_scene_037_a_game_without_a_pack_opens_the_world_from_its_text() {
    let file = std::env::temp_dir().join(format!("vibe-{}-town.vscene", std::process::id()));
    let path = file.to_str().expect("a path of text").to_owned();
    let text = town().to_json().expect("the town is written");
    std::fs::write(&file, text).expect("the scene file is written");
    let from = sources(vec![(path.as_str(), town())]);
    let pack = Pack::build(&[], worlds(&[path.as_str()]), &from).expect("the pack is built");

    let packed = Game::new().scene_pack_bytes(pack.pack.clone(), pack.index.clone());
    let (mut with_pack, in_pack) = play(packed, &path);
    let (mut without, in_text) = play(Game::new(), &path);
    std::fs::remove_file(&file).expect("the scene file is removed");

    assert!(state(&with_pack, in_pack).is_open());
    assert_eq!(names(&mut with_pack), ["Door", "House", "Region", "Shed"]);
    assert_eq!(loaded(&with_pack, in_pack), [HOUSE_CELL]);

    let WorldState::Open(whole) = state(&without, in_text) else {
        panic!("the text is not open: {:?}", state(&without, in_text));
    };
    let all = ["Door", "House", "Maple", "Mill", "Region", "Shed", "Trunk"];
    assert_eq!(names(&mut without), all);
    assert!(without
        .world()
        .resource::<Worlds>()
        .cells(in_text)
        .is_empty());
    let entities = SceneSpawner::entities(without.world(), whole).expect("the spawn");
    assert_eq!(entities.len(), 7);

    // A game without a pack and without the file: the world is failed.
    let (mut none, missing) = play(Game::new(), "worlds/not-a-file.vscene");
    assert!(state(&none, missing).is_failed());
    assert_eq!(names(&mut none), [] as [&str; 0]);
}
