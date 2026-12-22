//! A world with its layers on is the text scene that is spawned whole (REQ-SCENE-037),
//! its content names entities that are there (REQ-SCENE-040), and a game without a pack
//! turns the layers of a text scene on and off (REQ-SCENE-038).
//!
//! The world is the harbour of `town_pack::harbour`.

mod both_ways;
mod town_pack;

use both_ways::{by_id, engine_writers};
use serde_json::json;
use town_pack::harbour::{
    clone_of, harbour, in_layer, is_no_such_layer, layer, pack, parent_of, see, turn_off, turn_on,
    worlds, Seen, HARBOUR, TIDE_IN, TIDE_OUT,
};
use town_pack::{
    block, cell, game_with, id, load_point, named, names, open, point, registry, run, scene,
    sources, with, Lock, Pack, DISTANCES,
};
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneSources;

/// REQ-SCENE-037, criterion 12: with every cell loaded and every layer on, the running
/// world has the entities and the components of the text scene that is spawned whole.
#[test]
fn req_scene_037_with_every_cell_and_every_layer_the_world_is_the_text_scene() {
    // The writers of the engine have the layers of the entities (`InLayer`).
    let writers = engine_writers();
    let mut whole = World::new();
    whole.insert_resource(sources(vec![]));
    let spawned = SceneSpawner::spawn_with(&mut whole, &harbour(), &registry());
    let (of_text, warnings) = spawned.expect("the text scene spawns");
    assert_eq!(warnings, []);

    let far = WorldLoadSettings {
        load_distance: 1000.0,
        ..DISTANCES
    };
    let mut app = game_with(&pack(), far);
    let mut all = app.world_mut().resource_mut::<Worlds>();
    let world = all.open_with_layers(HARBOUR, [TIDE_IN]);
    load_point(&mut app, 0.0, 0.0);
    run(&mut app, &[world]);
    turn_on(&mut app, world, TIDE_OUT);
    run(&mut app, &[world]);

    let WorldState::Open(always_loaded) = worlds(&app).state(world) else {
        panic!("the harbour is not open");
    };
    let mut cells = worlds(&app).cells(world);
    cells.extend(worlds(&app).layer_cells(world, TIDE_IN));
    cells.extend(worlds(&app).layer_cells(world, TIDE_OUT));
    let mut spawns = vec![always_loaded];
    for (cell, state) in cells {
        let CellState::Loaded(spawn) = state else {
            panic!("the cell {cell:?} is not loaded");
        };
        spawns.push(spawn);
    }
    // The always loaded part, two cells, and three parts of cells with content of layers.
    assert_eq!(spawns.len(), 6);
    let in_game = by_id(app.world(), &spawns, &writers);
    let in_text = by_id(&whole, &[of_text], &writers);
    assert_eq!(in_text.len(), 7);
    assert_eq!(in_game, in_text);
}

/// REQ-SCENE-040, criterion 8, for the content of a layer: with a layer on, each lock of
/// an entity of the layer holds an entity that is in the running world. The chest names
/// its key, of the same layer and 21 units away: the two are one unit and appear together.
/// The lamp names the wall, which is always loaded.
#[test]
fn req_scene_040_the_content_of_a_layer_that_is_on_has_the_entities_that_it_names() {
    const PORT: &str = "worlds/port.vscene";
    let lock = |entity, key| with(entity, "Lock", json!({ "key": id(key) }));
    let entities = vec![
        block(1, "Wall", 0.0, 60.0, [100.0, 1.0, 1.0]),
        point(2, "Pier", 5.0, 5.0),
        in_layer(lock(point(3, "Chest", 4.0, 4.0), 4), TIDE_IN),
        in_layer(point(4, "Key", 25.0, 4.0), TIDE_IN),
        in_layer(lock(point(5, "Lamp", 6.0, 6.0), 1), TIDE_IN),
    ];
    let from = sources(vec![(PORT, scene("Port", entities))]);
    let pack = Pack::build(&[], town_pack::worlds(&[PORT]), &from).expect("the pack is built");
    // Only what the load point is nearly in is loaded.
    let near = WorldLoadSettings {
        load_distance: 2.0,
        remove_margin: 1.0,
        ..DISTANCES
    };
    let mut app = game_with(&pack, near);
    let port = open(&mut app, PORT);
    load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[port]);
    assert_eq!(names(&mut app), ["Pier", "Wall"]);

    turn_on(&mut app, port, TIDE_IN);
    run(&mut app, &[port]);

    assert_eq!(names(&mut app), ["Chest", "Key", "Lamp", "Pier", "Wall"]);
    // The chest and its key are in a cell that has content of the layer only: for the
    // content of no layer, that cell has nothing.
    let of_layer = worlds(&app).layer_cells(port, TIDE_IN);
    let of_layer: Vec<_> = of_layer.iter().map(|(of, _)| *of).collect();
    assert_eq!(of_layer, [cell(0, 0, 0), cell(2, 0, 0)]);
    let of_no_layer = worlds(&app).cell(port, cell(2, 0, 0));
    assert!(matches!(of_no_layer, CellState::NotLoaded));
    for (locked, key) in [("Chest", "Key"), ("Lamp", "Wall")] {
        let entity = named(&mut app, locked);
        let lock = app.world().get::<Lock>(entity);
        let lock = lock.unwrap_or_else(|| panic!("{locked} is there without its lock"));
        assert_eq!(lock.key.entity(), named(&mut app, key), "{locked}");
    }
}

/// A game without a pack, and the file of the harbour as a text scene.
fn game_of_text(name: &str) -> (App, std::path::PathBuf) {
    let file = format!("vibe-{}-{name}.vscene", std::process::id());
    let file = std::env::temp_dir().join(file);
    let text = harbour().to_json().expect("the harbour is written");
    std::fs::write(&file, text).expect("the scene file is written");
    let mut app = Game::new().resource(DISTANCES).into_app();
    app.insert_resource::<SceneSources>(sources(vec![]));
    (app, file)
}

/// REQ-SCENE-037, criterion 14, with layers: a game without a pack opens the world from
/// its text scene, without the content of the layers that are off. A layer that is on is
/// spawned whole, under the entities of the world, and a layer that is turned off is
/// removed before the systems of the next frame run.
#[test]
fn req_scene_038_a_world_from_its_text_scene_turns_its_layers_on_and_off() {
    let (mut app, file) = game_of_text("tides");
    app.insert_resource(Seen::default());
    app.add_system(see);
    let mut all = app.world_mut().resource_mut::<Worlds>();
    let harbour = all.open_with_layers(file.clone(), [TIDE_OUT]);
    run(&mut app, &[harbour]);
    // The text scene is read once: the layers do not need the file again.
    std::fs::remove_file(&file).expect("the scene file is removed");
    assert_eq!(names(&mut app), ["Crane", "Docks", "Quay", "Wreck"]);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Loaded);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Off);
    let docks = named(&mut app, "Docks");

    turn_on(&mut app, harbour, TIDE_IN);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loading);
    assert!(!worlds(&app).is_ready(harbour));
    turn_off(&mut app, harbour, TIDE_OUT);
    app.update();

    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loaded);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Off);
    assert!(worlds(&app).is_ready(harbour));
    let whole = ["Boat", "Crane", "Docks", "Mast", "Quay", "Ship"];
    assert_eq!(
        app.world().resource::<Seen>().0.last().expect("a frame"),
        &whole
    );
    assert_eq!(parent_of(&mut app, "Ship"), docks);
    assert_eq!(parent_of(&mut app, "Boat"), docks);
    assert_eq!(parent_of(&mut app, "Mast"), named(&mut app, "Ship"));
    assert!(worlds(&app).layer_cells(harbour, TIDE_IN).is_empty());
    let mut all = app.world_mut().resource_mut::<Worlds>();
    let unknown = all.turn_layer_on(harbour, "storm");
    assert!(is_no_such_layer(&unknown, "storm"), "{unknown:?}");

    // On again, the layer is spawned again. Closing the world removes the layers too.
    turn_on(&mut app, harbour, TIDE_OUT);
    app.update();
    assert_eq!(names(&mut app).len(), 7);
    app.world_mut().resource_mut::<Worlds>().close(harbour);
    app.update();
    assert_eq!(names(&mut app), [""; 0]);
}

/// Criterion 6, without a pack: a request that names a layer that the text scene does not
/// have fails, and nothing of the world is in the running world.
#[test]
fn req_scene_038_a_text_scene_without_the_layer_of_the_request_is_not_opened() {
    let (mut app, file) = game_of_text("storm");
    let mut all = app.world_mut().resource_mut::<Worlds>();
    let harbour = all.open_with_layers(file.clone(), ["storm"]);

    run(&mut app, &[harbour]);
    std::fs::remove_file(&file).expect("the scene file is removed");

    let WorldState::Failed(error) = worlds(&app).state(harbour) else {
        panic!("a world with a layer that it does not have is open");
    };
    assert!(is_no_such_layer::<()>(&Err(clone_of(&error)), "storm"));
    assert_eq!(names(&mut app), [""; 0]);
}

#[test]
fn req_scene_054_text_close_and_reopen_still_take_one_frame() {
    let (mut app, file) = game_of_text("reopen");
    let first = app.world_mut().resource_mut::<Worlds>().open(file.clone());
    app.update();
    let old = named(&mut app, "Docks");
    app.world_mut().resource_mut::<Worlds>().close(first);
    let next = app.world_mut().resource_mut::<Worlds>().open(file.clone());
    app.update();
    std::fs::remove_file(file).expect("temporary scene removed");
    assert!(matches!(worlds(&app).state(first), WorldState::Closed));
    assert!(worlds(&app).state(next).is_open());
    assert_ne!(named(&mut app, "Docks"), old);
}
