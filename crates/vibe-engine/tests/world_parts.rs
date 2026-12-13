//! The parts of a world on their way into the running world, where the way is not the
//! plain one (REQ-SCENE-039): a unit that is refused, a component that names a later unit,
//! and the order in which parts are asked for.
//!
//! The games have the yard of `town_pack/yard.rs` as a world, in a pack that they read
//! through a gate.

mod town_pack;

use std::time::Duration;

use town_pack::yard::{
    after_units, cell_state, game, is_ready, state, until_more, Gate, AT_ONCE, YARD,
};
use town_pack::{game_reading, load_point, named, names, open, run, Lock, Pack, DISTANCES, TOWN};
use vibe_engine::core::{App, Name};
use vibe_engine::prelude::*;
use vibe_engine::scene::{EntityIdMap, SceneError};

/// Gives the id of an entity of the yard to an entity of the game, so that the unit with
/// that id cannot be spawned.
fn take_id(app: &mut App, number: u128) {
    let mine = app.world_mut().spawn(Name::new("Mine"));
    let mut ids = app.world_mut().resource_mut::<EntityIdMap>();
    ids.insert(town_pack::id(number), mine);
}

/// A unit that cannot be spawned fails its part, and what appeared of the part is
/// removed: a cell is failed and the world stays open, and an always loaded part fails
/// the world.
#[test]
fn req_scene_039_a_unit_that_is_refused_takes_its_part_with_it() {
    let (mut app, _) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);
    run(&mut app, &[yard]);
    load_point(&mut app, 3.0, 3.0);
    assert_eq!(until_more(&mut app, 3), after_units(1));
    // The fourth unit of the cell has this id.
    take_id(&mut app, 14);
    let with_mine = |units| {
        let mut names = after_units(units);
        names.push("Mine".to_owned());
        names.sort();
        names
    };
    app.update();
    app.update();
    assert_eq!(names(&mut app), with_mine(3));
    assert!(matches!(cell_state(&app, yard), CellState::Loading));

    app.update();
    let CellState::Failed(error) = cell_state(&app, yard) else {
        panic!("the cell is {:?}", cell_state(&app, yard));
    };
    assert!(matches!(&*error, SceneError::IdInWorld { .. }), "{error:?}");
    assert_eq!(names(&mut app), with_mine(0));
    assert!(state(&app, yard).is_open());
    assert!(is_ready(&app, yard));
    for _ in 0..5 {
        app.update();
        assert_eq!(names(&mut app), with_mine(0));
    }

    // The third wall of another game has the id.
    let (mut app, _) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);
    assert_eq!(until_more(&mut app, 0), ["Wall A"]);
    take_id(&mut app, 3);
    app.update();
    assert_eq!(names(&mut app), ["Mine", "Wall A", "Wall B"]);
    assert!(matches!(state(&app, yard), WorldState::Waiting));
    app.update();
    let WorldState::Failed(error) = state(&app, yard) else {
        panic!("the world is {:?}", state(&app, yard));
    };
    assert!(matches!(&*error, SceneError::IdInWorld { .. }), "{error:?}");
    assert_eq!(names(&mut app), ["Mine"]);
    assert!(!is_ready(&app, yard));
}

/// The entity that the lock of an entity names, by the names of the two.
fn key_of(app: &mut App, name: &str) -> Option<String> {
    let locked = named(app, name);
    let key = app.world().get::<Lock>(locked)?.key.entity();
    let key = app.world().get::<Name>(key).expect("the key has a name");
    Some(key.0.clone())
}

/// A component that names an entity of a later unit of its part is read when the last
/// unit of the part appears: a cell that is loaded and a world that is open have it, as a
/// part has that is spawned in one step. It is left out until then.
#[test]
fn req_scene_039_a_component_that_names_a_later_unit_is_there_when_the_part_is() {
    let (mut app, _) = game(Duration::ZERO);
    let yard = open(&mut app, YARD);
    assert_eq!(until_more(&mut app, 0), ["Wall A"]);
    assert_eq!(key_of(&mut app, "Wall A"), None);
    app.update();
    assert_eq!(key_of(&mut app, "Wall A"), None);
    assert!(matches!(state(&app, yard), WorldState::Waiting));
    app.update();
    assert!(state(&app, yard).is_open());
    assert_eq!(key_of(&mut app, "Wall A").as_deref(), Some("Wall C"));

    load_point(&mut app, 3.0, 3.0);
    assert_eq!(until_more(&mut app, 3), after_units(1));
    for _ in 0..3 {
        assert_eq!(key_of(&mut app, "One"), None);
        app.update();
    }
    assert!(matches!(cell_state(&app, yard), CellState::Loading));
    assert_eq!(key_of(&mut app, "One"), None);
    app.update();
    assert!(cell_state(&app, yard).is_loaded());
    assert_eq!(key_of(&mut app, "One").as_deref(), Some("Five"));

    // With everything in one frame, the same.
    let (mut app, _) = game(AT_ONCE);
    let yard = open(&mut app, YARD);
    load_point(&mut app, 3.0, 3.0);
    run(&mut app, &[yard]);
    assert_eq!(key_of(&mut app, "Wall A").as_deref(), Some("Wall C"));
    assert_eq!(key_of(&mut app, "One").as_deref(), Some("Five"));
}

/// The cells of a world are asked for once the world is open, and not before: while the
/// always loaded part is on its way, a cell that a load point is near is not loaded, and
/// in the frame in which the world is open it is loading.
#[test]
fn req_scene_039_the_cells_of_a_world_wait_until_it_is_open() {
    let (mut app, _) = game(Duration::ZERO);
    load_point(&mut app, 3.0, 3.0);
    let yard = open(&mut app, YARD);
    let mut frames = 0;
    while !state(&app, yard).is_open() {
        assert!(matches!(cell_state(&app, yard), CellState::NotLoaded));
        assert!(app
            .world()
            .resource::<Worlds>()
            .cells(yard)
            .iter()
            .all(|(_, state)| matches!(state, CellState::NotLoaded)));
        app.update();
        frames += 1;
        assert!(frames < 50_000);
        std::thread::sleep(Duration::from_micros(200));
    }
    assert!(frames >= 3, "{frames} frames");
    assert!(matches!(cell_state(&app, yard), CellState::Loading));
    assert!(!is_ready(&app, yard));
    assert_eq!(names(&mut app).len(), 3);
}

/// Of the cells that are wanted in one frame, the nearest is given to the thread first,
/// whatever the order of the header (REQ-SCENE-037, criterion 7).
#[test]
fn req_scene_039_the_nearest_cell_is_read_first() {
    let far = WorldLoadSettings {
        load_distance: 15.0,
        ..DISTANCES
    };
    let cells_read = |x: f32, z: f32| -> Vec<String> {
        let gate = Gate::default();
        let mut app = game_reading(gate.in_front_of(Pack::of_town().reader()), far);
        let town = open(&mut app, TOWN);
        run(&mut app, &[town]);
        load_point(&mut app, x, z);
        run(&mut app, &[town]);
        let reads = gate.reads().into_iter().map(|(name, _)| name);
        reads.filter(|name| name.contains("/cells/")).collect()
    };
    let tree = "worlds/town.vscene/cells/0/-2_-1.vscene";
    let house = "worlds/town.vscene/cells/0/0_0.vscene";

    // 11.4 from the tree and 7.1 from the house.
    assert_eq!(cells_read(-4.0, 0.0), [house, tree]);
    // 6.5 from the tree and 12.5 from the house.
    assert_eq!(cells_read(-8.0, -5.0), [tree, house]);
}
