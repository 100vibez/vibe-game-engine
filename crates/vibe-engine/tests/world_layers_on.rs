//! A game turns the layers of a world on and off (REQ-SCENE-038).
//!
//! The world is the harbour of `town_pack::harbour`, in a pack. With the load distance of
//! the games, a load point at the quay is near what the cell of the quay has, and far from
//! what the cell of the crane has. `world_layers_text.rs` has the same for a game without
//! a pack.

mod town_pack;

use std::sync::{Arc, Mutex};

use town_pack::harbour::{
    clone_of, is_no_such_layer, layer, noting, pack, parent_of, see, turn_off, turn_on, worlds,
    Seen, HARBOUR, TIDE_IN, TIDE_OUT,
};
use town_pack::yard::Gate;
use town_pack::{
    cell, game_reading, load_point, loaded, move_to, named, names, open, run, DISTANCES,
};
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneError;

/// The entries of the pack with the content of the layers.
const SHIP_AT_QUAY: &str = "worlds/harbour.vscene/layers/0/cells/0/0_0.vscene";
const BOAT_AT_CRANE: &str = "worlds/harbour.vscene/layers/0/cells/0/2_0.vscene";
const WRECK_AT_QUAY: &str = "worlds/harbour.vscene/layers/1/cells/0/0_0.vscene";

type Read = Arc<Mutex<Vec<String>>>;

/// A game that has the harbour in its pack, and the names that it reads from the pack.
fn game() -> (App, Read) {
    let (reader, read) = noting(&pack());
    (game_reading(reader, DISTANCES), read)
}

/// The entries of layers that were read from the pack, in the order of the reads.
fn layers_read(read: &Read) -> Vec<String> {
    let read = read.lock().expect("the names").clone();
    let of_layers = read.into_iter().filter(|name| name.contains("/layers/"));
    of_layers.collect()
}

/// Criteria 1, 2, 3 and 5: a layer is off when its world is opened. Nothing of it is in
/// the running world then, near a load point or not, and no entry of it is read. A layer
/// that is turned on has its content in the cells that a load point is near, and from
/// then on its content is loaded and removed with the cells. A system reads all of this.
#[test]
fn req_scene_038_a_layer_is_off_until_a_system_turns_it_on() {
    let (mut app, read) = game();
    let harbour = open(&mut app, HARBOUR);
    let point = load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Docks", "Quay"]);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Off);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Off);
    assert!(!layer(&app, harbour, TIDE_IN).is_on());

    turn_on(&mut app, harbour, TIDE_IN);
    // At once the layer is on, and the world waits for its content.
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loading);
    assert!(layer(&app, harbour, TIDE_IN).is_on());
    assert!(!worlds(&app).is_ready(harbour));
    assert_eq!(layers_read(&read), [""; 0]);

    run(&mut app, &[harbour]);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loaded);
    assert!(layer(&app, harbour, TIDE_IN).is_loaded());
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Off);
    // The ship is at the quay. The boat is at the crane, far from the load point.
    assert_eq!(names(&mut app), ["Docks", "Mast", "Quay", "Ship"]);
    assert_eq!(parent_of(&mut app, "Ship"), named(&mut app, "Docks"));
    assert_eq!(parent_of(&mut app, "Mast"), named(&mut app, "Ship"));
    assert_eq!(layers_read(&read), [SHIP_AT_QUAY]);
    let of_layer = worlds(&app).layer_cells(harbour, TIDE_IN);
    let of_layer = of_layer.iter().map(|(of, state)| (*of, state.is_loaded()));
    let of_layer: Vec<_> = of_layer.collect();
    assert_eq!(of_layer, [(cell(0, 0, 0), true), (cell(0, 2, 0), false)]);
    assert_eq!(loaded(&app, harbour), [cell(0, 0, 0)]);

    move_to(&mut app, point, 25.0, 5.0);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Boat", "Crane", "Docks"]);
    assert_eq!(layers_read(&read), [SHIP_AT_QUAY, BOAT_AT_CRANE]);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loaded);
}

/// Criterion 5: while the content of a layer is read, the layer is loading and the world
/// is not ready, frame after frame. It is loaded in the frame in which the content is
/// there.
#[test]
fn req_scene_038_a_layer_is_loading_while_its_content_is_read() {
    let gate = Gate::default();
    let mut app = game_reading(gate.in_front_of(pack().reader()), DISTANCES);
    let harbour = open(&mut app, HARBOUR);
    load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);

    gate.set(true);
    turn_on(&mut app, harbour, TIDE_IN);
    for _ in 0..3 {
        app.update();
        assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loading);
        assert!(!worlds(&app).is_ready(harbour));
        assert_eq!(names(&mut app), ["Docks", "Quay"]);
    }
    let of_layer = worlds(&app).layer_cells(harbour, TIDE_IN);
    assert!(matches!(of_layer[0].1, CellState::Loading));
    gate.set(false);
    run(&mut app, &[harbour]);

    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loaded);
    assert_eq!(names(&mut app), ["Docks", "Mast", "Quay", "Ship"]);
}

/// Criteria 2 and 4: a layer that is turned off has none of its content in the running
/// world when the systems of the next frame run. Other content of the same cells stays,
/// that of no layer and that of another layer. While the layer is off, no entry of it is
/// read. Turned on again, its content is as the build made it.
#[test]
fn req_scene_038_a_layer_that_is_turned_off_is_gone_before_the_next_systems() {
    let (mut app, read) = game();
    app.insert_resource(Seen::default());
    app.add_system(see);
    let harbour = open(&mut app, HARBOUR);
    let point = load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);
    turn_on(&mut app, harbour, TIDE_IN);
    turn_on(&mut app, harbour, TIDE_OUT);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Docks", "Mast", "Quay", "Ship", "Wreck"]);
    let stay = ["Docks", "Quay", "Wreck"];
    let before = stay.map(|name| named(&mut app, name));

    turn_off(&mut app, harbour, TIDE_IN);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Off);
    app.update();

    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.0.last().expect("a frame"), &stay);
    assert_eq!(stay.map(|name| named(&mut app, name)), before);
    let of_layer = worlds(&app).layer_cells(harbour, TIDE_IN);
    assert_eq!(of_layer.len(), 2);
    let is_out = |state: &CellState| matches!(state, CellState::NotLoaded);
    assert!(of_layer.iter().all(|(_, state)| is_out(state)));
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Loaded);

    // Near the crane, nothing of the layer is read while it is off.
    assert_eq!(layers_read(&read), [SHIP_AT_QUAY, WRECK_AT_QUAY]);
    move_to(&mut app, point, 25.0, 5.0);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Crane", "Docks"]);
    assert_eq!(layers_read(&read), [SHIP_AT_QUAY, WRECK_AT_QUAY]);

    turn_on(&mut app, harbour, TIDE_IN);
    run(&mut app, &[harbour]);
    assert_eq!(names(&mut app), ["Boat", "Crane", "Docks"]);
    assert_eq!(layers_read(&read).last().expect("a read"), BOAT_AT_CRANE);
}

/// Criteria 2 and 4: a layer that is turned off while its content is on its way never
/// appears. No system of the game sees an entity of it.
#[test]
fn req_scene_038_a_layer_that_is_turned_off_while_it_loads_never_appears() {
    let (mut app, _) = game();
    app.insert_resource(Seen::default());
    app.add_system(see);
    let harbour = open(&mut app, HARBOUR);
    load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);

    // On and off between two frames: the engine never comes to the layer while it is on.
    turn_on(&mut app, harbour, TIDE_IN);
    turn_off(&mut app, harbour, TIDE_IN);
    run(&mut app, &[harbour]);
    // On for one frame, in which the engine asks for its content, and then off.
    turn_on(&mut app, harbour, TIDE_OUT);
    app.update();
    turn_off(&mut app, harbour, TIDE_OUT);
    run(&mut app, &[harbour]);
    app.update();

    let seen = &app.world().resource::<Seen>().0;
    let of_layers = ["Ship", "Mast", "Wreck"].map(str::to_owned);
    let has_layer = |names: &Vec<String>| of_layers.iter().any(|name| names.contains(name));
    assert!(!seen.iter().any(has_layer), "{seen:?}");
    assert_eq!(names(&mut app), ["Docks", "Quay"]);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Off);
}

/// Criterion 1: a layer that the request for the world names is on from the start. Its
/// content is there when the world is ready, and the other layers are off.
#[test]
fn req_scene_038_a_layer_that_the_request_names_is_on_from_the_start() {
    let (mut app, read) = game();
    let mut all = app.world_mut().resource_mut::<Worlds>();
    let harbour = all.open_with_layers(HARBOUR, [TIDE_OUT]);
    load_point(&mut app, 5.0, 5.0);

    run(&mut app, &[harbour]);

    assert_eq!(names(&mut app), ["Docks", "Quay", "Wreck"]);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Loaded);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Off);
    assert_eq!(layers_read(&read), [WRECK_AT_QUAY]);
}

/// Criterion 6: a name that the world does not have is an error that the caller gets as a
/// value, and nothing changes. So is a layer of a world that is not open. A request that
/// names such a layer as on fails, with nothing of the world in the running world.
#[test]
fn req_scene_038_a_name_that_the_world_does_not_have_is_an_error() {
    let (mut app, read) = game();
    let harbour = open(&mut app, HARBOUR);
    let mut all = app.world_mut().resource_mut::<Worlds>();
    // The world is not open yet.
    let early = all.turn_layer_on(harbour, TIDE_IN);
    assert!(matches!(early, Err(SceneError::WorldNotOpen)), "{early:?}");
    load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);
    turn_on(&mut app, harbour, TIDE_IN);
    run(&mut app, &[harbour]);
    let before = (names(&mut app), layers_read(&read));

    let mut all = app.world_mut().resource_mut::<Worlds>();
    let on = all.turn_layer_on(harbour, "storm");
    let off = all.turn_layer_off(harbour, "storm");
    let state = all.layer(harbour, "storm");
    assert!(is_no_such_layer(&on, "storm"), "{on:?}");
    assert!(is_no_such_layer(&off, "storm"), "{off:?}");
    assert!(is_no_such_layer(&state, "storm"), "{state:?}");
    let text = on.expect_err("no such layer").to_string();
    assert_eq!(
        text,
        "The world 'worlds/harbour.vscene' has no layer 'storm'"
    );
    assert!(all.layer_cells(harbour, "storm").is_empty());
    assert!(all.is_ready(harbour));
    app.update();
    assert_eq!((names(&mut app), layers_read(&read)), before);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loaded);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Off);

    // A closed world has no layer to turn on.
    app.world_mut().resource_mut::<Worlds>().close(harbour);
    app.update();
    let closed = worlds(&app).layer(harbour, TIDE_IN);
    assert!(
        matches!(closed, Err(SceneError::WorldNotOpen)),
        "{closed:?}"
    );

    let mut all = app.world_mut().resource_mut::<Worlds>();
    let stormy = all.open_with_layers(HARBOUR, [TIDE_IN, "storm"]);
    run(&mut app, &[stormy]);
    let WorldState::Failed(error) = worlds(&app).state(stormy) else {
        panic!("a world with a layer that it does not have is open");
    };
    assert!(is_no_such_layer::<()>(&Err(clone_of(&error)), "storm"));
    assert_eq!(names(&mut app), [""; 0]);
    assert_eq!(layers_read(&read), before.1);
}

/// Criterion 6: a world that is on its way has no layer to turn on or to read. The answer
/// is an error, and the world opens with its layers off.
#[test]
fn req_scene_038_a_world_that_is_not_open_yet_has_no_layer_to_turn_on() {
    let gate = Gate::default();
    let mut app = game_reading(gate.in_front_of(pack().reader()), DISTANCES);
    gate.set(true);
    let harbour = open(&mut app, HARBOUR);
    load_point(&mut app, 5.0, 5.0);
    app.update();
    app.update();
    assert!(matches!(worlds(&app).state(harbour), WorldState::Waiting));

    let mut all = app.world_mut().resource_mut::<Worlds>();
    let answers = [
        all.turn_layer_on(harbour, TIDE_IN),
        all.turn_layer_off(harbour, TIDE_IN),
        all.layer(harbour, TIDE_IN).map(drop),
    ];
    for answer in answers {
        assert!(
            matches!(answer, Err(SceneError::WorldNotOpen)),
            "{answer:?}"
        );
    }
    gate.set(false);
    run(&mut app, &[harbour]);

    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Off);
    assert_eq!(names(&mut app), ["Docks", "Quay"]);
}

/// Criterion 7: turning a layer on that is on, or off that is off, changes nothing. The
/// content of a layer that is on stays as it is, and nothing is read.
#[test]
fn req_scene_038_turning_a_layer_to_what_it_is_changes_nothing() {
    let (mut app, read) = game();
    let harbour = open(&mut app, HARBOUR);
    load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[harbour]);
    turn_on(&mut app, harbour, TIDE_IN);
    run(&mut app, &[harbour]);
    let ship = named(&mut app, "Ship");
    let before = (names(&mut app), layers_read(&read));

    turn_on(&mut app, harbour, TIDE_IN);
    turn_off(&mut app, harbour, TIDE_OUT);
    // The layer that is on is not on its way again.
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loaded);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Off);
    assert!(worlds(&app).is_ready(harbour));
    app.update();
    app.update();

    assert_eq!(named(&mut app, "Ship"), ship);
    assert_eq!((names(&mut app), layers_read(&read)), before);
    assert_eq!(layer(&app, harbour, TIDE_IN), LayerState::Loaded);
    assert_eq!(layer(&app, harbour, TIDE_OUT), LayerState::Off);

    // Off and on again between two frames: the engine finds the layer on, as it was.
    turn_off(&mut app, harbour, TIDE_IN);
    turn_on(&mut app, harbour, TIDE_IN);
    run(&mut app, &[harbour]);
    assert_eq!(named(&mut app, "Ship"), ship);
    assert_eq!((names(&mut app), layers_read(&read)), before);
}
