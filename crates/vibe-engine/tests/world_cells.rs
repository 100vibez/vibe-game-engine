//! The cells of an open world follow the load points of the game (REQ-SCENE-037).
//!
//! The games have the town of `town_pack` as a world, in a pack. They are put together with
//! `Game::into_app`, which opens no window, and run frame by frame. The town has a tree in
//! a cell of level 0, a house and a shed in another, and a mill in a cell of level 1. The
//! box around the tree is x -15.5 to -14.5 and z -5.5 to -4.5, that of the house and the
//! shed is x 3 to 8 and z 1 to 7, and that of the mill is x 89 to 101 and z -1 to 11.

mod town_pack;

use glam::Vec3;
use town_pack::{
    cell, game, game_with, id, load_point, loaded, move_to, named, names, open, run, Door, Pack,
    DISTANCES, HOUSE_CELL, MILL_CELL, TOWN, TREE_CELL,
};
use vibe_engine::core::{App, Children, ChildrenIds, GlobalTransform, Name, Parent};
use vibe_engine::prelude::*;
use vibe_engine::scene::Cell;

/// A game with the town open, after its first frame.
fn in_town() -> (App, WorldRequest) {
    let mut app = game();
    let town = open(&mut app, TOWN);
    run(&mut app, &[town]);
    (app, town)
}

/// Moves a load point, runs a frame, and gives the cells that are loaded then.
fn step(app: &mut App, town: WorldRequest, point: Entity, x: f32, z: f32) -> Vec<Cell> {
    move_to(app, point, x, z);
    run(app, &[town]);
    loaded(app, town)
}

fn handle_of(app: &App, town: WorldRequest, cell: Cell) -> SceneHandle {
    let state = app.world().resource::<Worlds>().cell(town, cell);
    let CellState::Loaded(handle) = state else {
        panic!("the cell {cell:?} is not loaded: {state:?}");
    };
    handle
}

/// Criteria 2 to 5: a load point that crosses the town. A cell is loaded when the point
/// is nearer than 10 to the box of its content, and removed when it is 14 away. The cell
/// of the mill is of level 1 and has twice the distances.
#[test]
fn req_scene_037_a_load_point_that_moves_loads_and_removes_cells() {
    let (mut app, town) = in_town();
    let point = load_point(&mut app, -30.0, -5.0);
    // The distances are measured on the ground: the height of the point changes nothing.
    let mut place = app.world_mut().get_mut::<Transform>(point);
    place.as_mut().expect("a place").position.y = 500.0;
    let steps: [(f32, f32, &[Cell], &str); 10] = [
        (-30.0, -5.0, &[], "14.5 from the tree"),
        (-25.0, -5.0, &[TREE_CELL], "9.5 from the tree"),
        (-10.0, -5.0, &[TREE_CELL], "14.3 from the house"),
        (
            -3.0,
            5.0,
            &[HOUSE_CELL],
            "14.9 from the tree, 6 from the house",
        ),
        (20.0, 5.0, &[HOUSE_CELL], "12 from the house: it stays"),
        (23.0, 5.0, &[], "15 from the house"),
        (68.0, 5.0, &[], "21 from the mill"),
        (
            70.0,
            5.0,
            &[MILL_CELL],
            "19 from the mill, with a load distance of 20",
        ),
        (
            128.0,
            5.0,
            &[MILL_CELL],
            "27 from the mill: it stays up to 28",
        ),
        (130.0, 5.0, &[], "29 from the mill"),
    ];

    for (x, z, wanted, why) in steps {
        move_to(&mut app, point, x, z);
        app.world_mut()
            .get_mut::<Transform>(point)
            .expect("a place")
            .position
            .y = 500.0;
        run(&mut app, &[town]);
        assert_eq!(loaded(&app, town), wanted, "at {x}, {z}: {why}");
    }

    assert_eq!(names(&mut app), ["Region"]);
    move_to(&mut app, point, 5.0, 5.0);
    run(&mut app, &[town]);
    assert_eq!(names(&mut app), ["Door", "House", "Region", "Shed"]);
}

/// Criteria 2 and 6: each load point keeps the cells that are near it. A point can be
/// added and removed at any time, and with none only the always loaded part is there.
#[test]
fn req_scene_037_each_load_point_keeps_the_cells_near_it() {
    let (mut app, town) = in_town();
    assert_eq!(loaded(&app, town), []);

    let at_the_tree = load_point(&mut app, -15.0, -5.0);
    let at_the_mill = load_point(&mut app, 95.0, 5.0);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [TREE_CELL, MILL_CELL]);
    assert_eq!(names(&mut app), ["Maple", "Mill", "Region", "Trunk"]);

    app.world_mut().despawn(at_the_tree);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [MILL_CELL]);

    app.world_mut().remove::<LoadPoint>(at_the_mill);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), []);
    assert_eq!(names(&mut app), ["Region"]);

    app.world_mut().insert(at_the_mill, LoadPoint);
    let at_the_house = load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [HOUSE_CELL, MILL_CELL]);

    // A place that is not a number is no load point.
    move_to(&mut app, at_the_house, f32::NAN, 5.0);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [MILL_CELL]);
}

/// Criterion 2: a load point under a parent is where the parent took it. The engine
/// computes that place late in a frame, so the cell is there one frame later.
#[test]
fn req_scene_037_a_load_point_under_a_parent_is_where_the_parent_took_it() {
    let (mut app, town) = in_town();
    let cart = load_point(&mut app, 300.0, 300.0);
    app.world_mut().remove::<LoadPoint>(cart);
    app.world_mut().insert(cart, GlobalTransform::default());
    // The seat is 2 beside the cart, which is far from everything.
    let seat = (
        Transform::from_xyz(2.0, 0.0, 0.0),
        GlobalTransform::default(),
        LoadPoint,
        Parent(cart),
    );
    let seat = app.world_mut().spawn(seat);
    run(&mut app, &[town]);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), []);

    // The cart goes to the tree. The seat itself did not move.
    move_to(&mut app, cart, -17.0, -5.0);
    run(&mut app, &[town]);
    run(&mut app, &[town]);

    assert_eq!(loaded(&app, town), [TREE_CELL]);
    let own = app.world().get::<Transform>(seat).expect("a place");
    assert_eq!(own.position, Vec3::new(2.0, 0.0, 0.0));
}

/// Criterion 5: a point that goes to and fro over the load distance does not load and
/// remove the cell each time. The cell is removed at the remove distance, and is then
/// loaded again only inside the load distance.
#[test]
fn req_scene_037_a_point_that_goes_to_and_fro_loads_a_cell_once() {
    let (mut app, town) = in_town();
    let point = load_point(&mut app, -8.5, 5.0);
    run(&mut app, &[town]);
    // 11.5 from the house: farther than the load distance.
    assert_eq!(loaded(&app, town), []);

    assert_eq!(step(&mut app, town, point, -5.0, 5.0), [HOUSE_CELL]);
    let first = handle_of(&app, town, HOUSE_CELL);
    for _ in 0..3 {
        assert_eq!(step(&mut app, town, point, -8.5, 5.0), [HOUSE_CELL]);
        assert_eq!(step(&mut app, town, point, -5.0, 5.0), [HOUSE_CELL]);
    }
    // The same spawn all the time: the cell was not loaded again.
    assert_eq!(handle_of(&app, town, HOUSE_CELL), first);

    // 14 from the house is the remove distance.
    assert_eq!(step(&mut app, town, point, -10.9, 5.0), [HOUSE_CELL]);
    assert_eq!(step(&mut app, town, point, -11.0, 5.0), []);
    assert_eq!(step(&mut app, town, point, -8.5, 5.0), []);
    assert_eq!(step(&mut app, town, point, -6.9, 5.0), [HOUSE_CELL]);
    assert_ne!(handle_of(&app, town, HOUSE_CELL), first);
}

/// Criterion 3: a game changes the distances while it runs.
#[test]
fn req_scene_037_the_distances_are_a_setting_that_a_game_changes() {
    let (mut app, town) = in_town();
    // 11.5 from the house, and far from the tree and from the mill.
    load_point(&mut app, 19.5, 5.0);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), []);

    app.world_mut()
        .resource_mut::<WorldLoadSettings>()
        .load_distance = 12.0;
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [HOUSE_CELL]);

    // 11.5 from the house is now the remove distance: a margin under zero is zero.
    *app.world_mut().resource_mut::<WorldLoadSettings>() = WorldLoadSettings {
        load_distance: 11.5,
        remove_margin: -3.0,
        ..DISTANCES
    };
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), []);

    // Over the box of a cell the distance is zero, however large the box is.
    load_point(&mut app, 95.0, 5.0);
    app.world_mut()
        .resource_mut::<WorldLoadSettings>()
        .load_distance = 0.5;
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [MILL_CELL]);
}

/// The spawns of the cells of the tree and of the house, loaded in one frame by a point.
/// A spawn that was made earlier has the smaller handle.
fn tree_and_house(x: f32, z: f32) -> (SceneHandle, SceneHandle) {
    let far = WorldLoadSettings {
        load_distance: 15.0,
        ..DISTANCES
    };
    let mut app = game_with(&Pack::of_town(), far);
    let town = open(&mut app, TOWN);
    load_point(&mut app, x, z);
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [TREE_CELL, HOUSE_CELL]);
    (
        handle_of(&app, town, TREE_CELL),
        handle_of(&app, town, HOUSE_CELL),
    )
}

/// Criterion 7: of two cells that are wanted in the same frame, the nearer one is loaded
/// first, whatever their order in the header of the world.
#[test]
fn req_scene_037_the_nearer_cell_is_loaded_first() {
    // 11.4 from the tree and 7.1 from the house.
    let (tree, house) = tree_and_house(-4.0, 0.0);
    assert!(house < tree, "{house} {tree}");

    // 6.5 from the tree and 12.5 from the house.
    let (tree, house) = tree_and_house(-8.0, -5.0);
    assert!(tree < house, "{tree} {house}");
}

fn ids_under(app: &App, parent: Entity) -> Vec<u128> {
    let ids = app.world().get::<ChildrenIds>(parent).expect("the list");
    ids.0.iter().map(|id| id.as_u128()).collect()
}

/// Criterion 8: the entities of a cell are one spawn, with the handle of the cell, and are
/// in the map of ids. Removing the cell removes those that are alive, wherever the game
/// took them, and leaves an entity that the game made in code.
#[test]
fn req_scene_037_a_removed_cell_takes_its_entities_and_leaves_those_of_the_game() {
    let (mut app, town) = in_town();
    let point = load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[town]);
    let handle = handle_of(&app, town, HOUSE_CELL);
    let of_cell = SceneSpawner::entities(app.world(), handle).expect("the spawn");
    let [house, door, shed] = ["House", "Door", "Shed"].map(|name| named(&mut app, name));
    assert_eq!(of_cell, [house, door, shed]);
    let region = named(&mut app, "Region");
    for (entity, number) in [(house, 2), (door, 3), (shed, 4)] {
        let world = app.world();
        assert_eq!(world.get::<InScene>(entity), Some(&InScene(handle)));
        let ids = world.resource::<EntityIdMap>();
        assert_eq!(ids.get_entity(id(number)), Some(entity));
    }
    // The house and the shed are under the region, which is always loaded.
    let above = app.world().get::<Parent>(house).map(|parent| parent.get());
    assert_eq!(above, Some(region));
    assert_eq!(ids_under(&app, region), [2, 4]);

    // The game takes the shed far away and the door out of the house, and puts a cat of
    // its own in the house.
    move_to(&mut app, shed, 900.0, 900.0);
    app.world_mut().remove_parent(door);
    let cat = app.world_mut().spawn((Name::new("Cat"), Parent(house)));
    run(&mut app, &[town]);
    assert_eq!(loaded(&app, town), [HOUSE_CELL]);

    assert_eq!(step(&mut app, town, point, 50.0, 5.0), []);

    assert_eq!(names(&mut app), ["Cat", "Region"]);
    let world = app.world();
    assert!(world.get::<Parent>(cat).is_none());
    let ids = world.resource::<EntityIdMap>();
    assert_eq!(
        [2, 3, 4].map(|number| ids.get_entity(id(number))),
        [None; 3]
    );
    assert_eq!(ids.get_entity(id(1)), Some(region));
    assert_eq!(ids_under(&app, region), [] as [u128; 0]);
    assert!(SceneSpawner::entities(world, handle).is_err());
}

/// Criterion 9: a cell that is loaded a second time is as the build made it. What the game
/// changed in it is not kept.
#[test]
fn req_scene_037_a_cell_that_is_loaded_again_is_as_the_build_made_it() {
    let (mut app, town) = in_town();
    let point = load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[town]);
    let [house, door, shed] = ["House", "Door", "Shed"].map(|name| named(&mut app, name));
    let built = app
        .world()
        .get::<Transform>(house)
        .expect("a place")
        .position;
    assert_eq!(app.world().get::<Door>(door), Some(&Door { open: true }));

    // The game shuts the door, moves the house and removes the shed.
    app.world_mut().get_mut::<Door>(door).expect("a door").open = false;
    move_to(&mut app, house, 6.0, 6.0);
    app.world_mut().despawn(shed);
    assert_eq!(step(&mut app, town, point, 50.0, 5.0), []);
    assert_eq!(step(&mut app, town, point, 5.0, 5.0), [HOUSE_CELL]);

    assert_eq!(names(&mut app), ["Door", "House", "Region", "Shed"]);
    let [house, door, shed] = ["House", "Door", "Shed"].map(|name| named(&mut app, name));
    let world = app.world();
    assert_eq!(world.get::<Door>(door), Some(&Door { open: true }));
    let place = world.get::<Transform>(house).expect("a place").position;
    assert_eq!((place, built), (Vec3::new(5.0, 0.0, 5.0), place));
    // The region has each of them once, by entity and by id.
    let region = world.get::<Parent>(house).expect("a parent").get();
    let under: Vec<Entity> = world
        .get::<Children>(region)
        .expect("children")
        .iter()
        .copied()
        .collect();
    assert_eq!(under, [house, shed]);
    assert_eq!(ids_under(&app, region), [2, 4]);
}

/// Criterion 10: a system reads the state of each cell. A cell that the world has no
/// content in is not loaded.
#[test]
fn req_scene_037_a_system_reads_the_state_of_each_cell() {
    let (mut app, town) = in_town();
    load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[town]);

    let worlds = app.world().resource::<Worlds>();
    let cells = worlds.cells(town);
    let places: Vec<Cell> = cells.iter().map(|(cell, _)| *cell).collect();
    assert_eq!(places, [TREE_CELL, HOUSE_CELL, MILL_CELL]);
    let are_loaded: Vec<bool> = cells.iter().map(|(_, state)| state.is_loaded()).collect();
    assert_eq!(are_loaded, [false, true, false]);
    assert!(matches!(worlds.cell(town, TREE_CELL), CellState::NotLoaded));
    assert!(matches!(
        worlds.cell(town, HOUSE_CELL),
        CellState::Loaded(_)
    ));
    assert!(matches!(
        worlds.cell(town, cell(0, 7, 7)),
        CellState::NotLoaded
    ));
    assert!(!worlds.cell(town, HOUSE_CELL).is_failed());
}
