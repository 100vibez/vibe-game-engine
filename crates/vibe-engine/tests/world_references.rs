//! Entities of a world that refer to each other are loaded together (REQ-SCENE-040): a
//! game opens a world whose entities name each other, and loads its cells.
//!
//! The court has a wall that is too long for the grid, so it is always loaded, and four
//! cells. Things in a cell name things in the same cell, in another cell and the wall, and
//! the wall names a gate.

mod town_pack;

use std::time::Duration;

use serde_json::json;
use town_pack::yard::until_more;
use town_pack::{
    block, cell, game_with, id, load_point, loaded, named, names, open, point, run, scene, sources,
    with, worlds, Lock, Pack, DISTANCES,
};
use vibe_engine::core::{App, Name};
use vibe_engine::prelude::*;
use vibe_engine::scene::{Cell, EntityData, EntityIdMap, ReferenceEffect};

const COURT: &str = "worlds/court.vscene";

/// Each entity with a lock, with the entity that its lock names.
const LOCKS: [(&str, &str); 5] = [
    ("Wall", "Gate"),
    ("Door", "Switch"),
    ("Lamp", "Wall"),
    ("Bell", "Rope"),
    ("Chest", "Key"),
];

fn lock(entity: EntityData, key: u128) -> EntityData {
    with(entity, "Lock", json!({ "key": id(key) }))
}

fn pack() -> Pack {
    let entities = vec![
        lock(block(1, "Wall", 0.0, 60.0, [100.0, 1.0, 1.0]), 2),
        point(2, "Gate", 5.0, 50.0),
        // The door is written first and the switch last, with three units between them.
        lock(point(11, "Door", 1.0, 1.0), 15),
        point(12, "Two", 2.0, 2.0),
        point(16, "Leaf", 0.0, 0.0).with_parent(id(13)),
        point(13, "Three", 3.0, 3.0),
        point(14, "Four", 4.0, 4.0),
        point(15, "Switch", 5.0, 5.0),
        lock(point(21, "Lamp", 15.0, 31.0), 1),
        lock(point(22, "Bell", 31.0, 31.0), 23),
        point(23, "Rope", 38.0, 31.0),
        // The chest and its key are in two cells of level 0.
        lock(point(24, "Chest", 31.0, 1.0), 25),
        point(25, "Key", 45.0, 1.0),
    ];
    let from = sources(vec![(COURT, scene("Court", entities))]);
    Pack::build(&[], worlds(&[COURT]), &from).expect("the pack is built")
}

fn game(pack: &Pack, settings: WorldLoadSettings) -> (App, WorldRequest) {
    let mut app = game_with(pack, settings);
    let court = open(&mut app, COURT);
    run(&mut app, &[court]);
    assert_eq!(names(&mut app), ["Gate", "Wall"]);
    (app, court)
}

/// Checks each entity of the running world that has a lock in the scene: it has its lock,
/// and the lock holds the entity that it names, which is in the running world and is the
/// one that the map of ids has. Returns the number of the locks.
#[track_caller]
fn locks_hold_loaded_entities(app: &mut App) -> usize {
    let there = names(app);
    let mut locks = 0;
    for (locked, key) in LOCKS {
        if !there.iter().any(|name| name == locked) {
            continue;
        }
        let entity = named(app, locked);
        let world = app.world();
        let lock = world.get::<Lock>(entity);
        let lock = lock.unwrap_or_else(|| panic!("{locked} is there without its lock"));
        let name = world.get::<Name>(lock.key.entity());
        assert_eq!(name.map(|name| name.0.as_str()), Some(key), "{locked}");
        let ids = world.resource::<EntityIdMap>();
        assert_eq!(ids.get_entity(lock.key.id()), Some(lock.key.entity()));
        locks += 1;
    }
    locks
}

/// Criteria 1, 3, 5 and 7, in a pack: the report of the build has each reference that
/// joined units or made a unit always loaded, and the header has the cells that follow.
#[test]
fn req_scene_040_the_pack_has_the_joined_units_and_the_report() {
    let pack = pack();
    let world = &pack.report.worlds[0];

    let cells: Vec<(Cell, u32)> = world
        .header
        .cells
        .iter()
        .map(|of| (of.cell, of.entities))
        .collect();
    assert_eq!(
        cells,
        [
            (cell(0, 0, 0), 6),
            (cell(0, 1, 3), 1),
            (cell(0, 3, 3), 2),
            // The chest and the key, 14 apart: a cell of level 1.
            (cell(1, 1, 0), 2)
        ]
    );
    let references: Vec<(&str, &str, &str, ReferenceEffect)> = world
        .parts
        .references
        .iter()
        .map(|it| {
            (
                it.entity.as_str(),
                it.component.as_str(),
                it.named.as_str(),
                it.effect,
            )
        })
        .collect();
    let joined = ReferenceEffect::JoinedUnits;
    assert_eq!(
        references,
        [
            ("Wall", "Lock", "Gate", ReferenceEffect::MadeAlwaysLoaded),
            ("Door", "Lock", "Switch", joined),
            ("Bell", "Lock", "Rope", joined),
            ("Chest", "Lock", "Key", joined)
        ]
    );
    assert_eq!(world.warnings, []);
}

/// Criterion 8: each cell of the world is loaded alone, in a game of its own. Each lock
/// of an entity of the running world holds an entity that is in the running world.
#[test]
fn req_scene_040_each_cell_alone_has_the_entities_that_it_names() {
    let pack = pack();
    // Only a cell that the load point is in, or nearly, is loaded.
    let near = WorldLoadSettings {
        load_distance: 1.0,
        remove_margin: 1.0,
        ..DISTANCES
    };
    let mut locks = Vec::new();
    for of in &pack.report.worlds[0].header.cells {
        let (mut app, court) = game(&pack, near);
        let middle = of.bounds.center();
        load_point(&mut app, middle.x, middle.z);
        run(&mut app, &[court]);

        assert_eq!(loaded(&app, court), [of.cell]);
        assert_eq!(names(&mut app).len(), 2 + of.entities as usize);
        locks.push(locks_hold_loaded_entities(&mut app));
    }
    // The lock of the wall, and in each cell the one lock of the cell.
    assert_eq!(locks, [2, 2, 2, 2]);
}

/// The names of the always loaded part and of more entities, sorted.
fn with_always(more: &[&str]) -> Vec<String> {
    let all = ["Gate", "Wall"].iter().chain(more);
    let mut names: Vec<String> = all.map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}

/// A joined unit is one unit for the game: with a budget of zero the door and its switch
/// appear in one frame, and the door has its lock in that frame. The other units of the
/// cell follow, one in each frame. No frame has an entity of a cell without its lock.
#[test]
fn req_scene_040_a_joined_unit_appears_whole_in_one_frame() {
    let slow = WorldLoadSettings {
        budget: Duration::ZERO,
        ..DISTANCES
    };
    let (mut app, court) = game(&pack(), slow);
    let cell_state = |app: &App| app.world().resource::<Worlds>().cell(court, cell(0, 0, 0));
    load_point(&mut app, 3.0, 3.0);

    assert_eq!(until_more(&mut app, 2), with_always(&["Door", "Switch"]));
    assert_eq!(locks_hold_loaded_entities(&mut app), 2);
    assert!(matches!(cell_state(&app), CellState::Loading));

    let later: [&[&str]; 3] = [
        &["Door", "Switch", "Two"],
        &["Door", "Switch", "Two", "Leaf", "Three"],
        &["Door", "Switch", "Two", "Leaf", "Three", "Four"],
    ];
    for there in later {
        app.update();
        assert_eq!(names(&mut app), with_always(there));
        assert_eq!(locks_hold_loaded_entities(&mut app), 2);
    }
    assert!(cell_state(&app).is_loaded());
    assert_eq!(loaded(&app, court), [cell(0, 0, 0)]);
}

/// A load point crosses the court with a budget of zero. After every frame, each entity
/// of a cell that has a lock in the scene has it, with an entity that is loaded.
#[test]
fn req_scene_040_no_frame_has_a_reference_to_an_entity_that_is_not_loaded() {
    let slow = WorldLoadSettings {
        budget: Duration::ZERO,
        ..DISTANCES
    };
    let (mut app, court) = game(&pack(), slow);
    let point = load_point(&mut app, -20.0, -20.0);
    let mut most = 0;
    // Along the diagonal, then along z of 1, where the chest and its key are.
    let diagonal = (-20..=45).map(|step| (step as f32, step as f32));
    let along = (-20..=60).map(|step| (step as f32, 1.0));
    for (x, z) in diagonal.chain(along) {
        town_pack::move_to(&mut app, point, x, z);
        app.update();
        most = most.max(locks_hold_loaded_entities(&mut app));
        std::thread::sleep(Duration::from_micros(200));
    }
    run(&mut app, &[court]);
    locks_hold_loaded_entities(&mut app);
    assert!(most >= 3, "at most {most} locks were in the running world");
}
