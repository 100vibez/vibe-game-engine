//! The parts of a built world put a joined unit into a world as one, and a loaded cell
//! names only entities that are loaded (REQ-SCENE-040).

use super::*;

/// A cell says which of its entities are put into a world together: the two of each
/// reference that joined units. `into_units` gives them as one unit, in the order of the
/// part. The bytes of the part keep it.
#[test]
fn req_scene_040_a_joined_unit_is_one_unit_of_its_cell() {
    let world = built(vec![
        point(1, "Well", 1.0, 1.0),
        lock(point(2, "Door", 2.0, 2.0), id(5)),
        point(3, "Stone", 3.0, 3.0),
        point(4, "Lever", 1.0, 0.0).with_parent(id(5)),
        point(5, "Switch", 5.0, 5.0),
        lock(point(6, "Bell", 6.0, 6.0), id(2)),
    ]);
    let [cell] = &world.cells[..] else {
        panic!("the world has {} cells", world.cells.len());
    };
    assert_eq!(cell.together, [(id(2), id(5)), (id(6), id(2))]);

    let bytes = cell.to_bytes().expect("the bytes");
    let read = RuntimeScene::from_bytes(&bytes).expect("the part is read");
    assert_eq!(&read, cell);
    let units = read.into_units().expect("the units");

    assert_eq!(
        names_of(&units),
        [
            vec!["Well"],
            vec!["Door", "Lever", "Switch", "Bell"],
            vec!["Stone"]
        ]
    );

    // A part that names an entity that it does not have is not divided.
    let mut wrong = cell.clone();
    wrong.together.push((id(1), id(77)));
    let refused = wrong.into_units();
    let Err(SceneError::RuntimeScene(why)) = &refused else {
        panic!("{refused:?}");
    };
    assert!(why.contains(&id(77).to_string()), "{why}");
}

/// A street that is always loaded for its size, with a name and a place of its own.
fn street_at(number: u128, name: &str, z: f32) -> EntityData {
    let mut street = street(number);
    street.name = name.to_owned();
    street.transform.position.z = z;
    street
}

/// REQ-SCENE-039, criterion 6: the always loaded part says which of its entities are put
/// into a world together: each entity of the part with each entity of the part that a
/// component of it names. So a game puts the two into the running world in one frame,
/// though each is always loaded for a reason of its own. An entity of the part that names
/// none of it, and that none of it names, stays a unit of its own.
#[test]
fn req_scene_039_always_loaded_entities_that_name_each_other_are_one_unit() {
    let world = built(vec![
        // The first street names the last. The ring of the second names itself and an id
        // of no entity.
        lock(street_at(1, "North", 60.0), id(3)),
        ring(street_at(2, "Middle", 70.0), &[2, 99]),
        street_at(3, "South", 80.0),
        // The door is in a cell, and the street that it names is not put with it.
        lock(point(4, "Door", 1.0, 1.0), id(2)),
        // Two components of the last street name the first.
        ring(lock(street_at(5, "West", 90.0), id(1)), &[1]),
        // Another street names the last too.
        lock(street_at(6, "East", 100.0), id(3)),
    ]);
    let part = &world.always_loaded;
    let together = [(id(1), id(3)), (id(5), id(1)), (id(6), id(3))];
    assert_eq!(part.together, together);
    assert_eq!(world.parts.references, []);
    assert!(world.cells.iter().all(|cell| cell.together.is_empty()));

    let bytes = part.to_bytes().expect("the bytes");
    let read = RuntimeScene::from_bytes(&bytes).expect("the part is read");
    let units = read.into_units().expect("the units");

    assert_eq!(
        names_of(&units),
        [vec!["North", "South", "West", "East"], vec!["Middle"]]
    );
}

/// REQ-SCENE-039, criterion 6: every component of the always loaded part that names an
/// entity of that part is read with its unit. Each unit is put into a world in the order
/// of the part, and no unit gives a warning: none waits for a unit after it.
#[test]
fn req_scene_039_no_unit_of_the_always_loaded_part_waits_for_another() {
    let world = built(vec![
        lock(street_at(1, "North", 60.0), id(3)),
        street_at(2, "Middle", 70.0),
        street_at(3, "South", 80.0),
        // The gate is always loaded because the last street names it.
        point(4, "Gate", 5.0, 5.0),
        lock(street_at(5, "West", 90.0), id(4)),
    ]);
    let units = world.always_loaded.into_units().expect("the units");
    assert_eq!(units.len(), 3);
    let mut running = World::new();
    running.insert_resource(registry());

    let mut spawn = None;
    for unit in &units {
        let put = SceneSpawner::spawn_runtime_unit_reporting(&mut running, spawn, unit);
        let (handle, warnings) = put.expect("the unit is spawned");
        assert_eq!(warnings, [], "{:?}", names_in(unit));
        spawn = Some(handle);
        // Every lock that is in the world holds an entity that is in the world.
        for named in references_in(&mut running) {
            assert!(running.contains(named.entity()));
        }
    }
    assert_eq!(references_in(&mut running).len(), 2);
}

/// A town for criterion 8: a street that is always loaded and names a gate, and things in
/// several cells that name each other, the street, and things in other cells.
fn town() -> BuiltWorld {
    built(vec![
        lock(street(1), id(2)),
        point(2, "Gate", 5.0, 5.0),
        lock(point(3, "Door", 1.0, 1.0), id(4)),
        point(4, "Switch", 15.0, 1.0),
        lock(point(5, "Shed", 31.0, 31.0), id(1)),
        ring(point(6, "Keeper", 33.0, 33.0), &[5, 1, 7]),
        point(7, "Lamp", 38.0, 38.0),
        lock(point(8, "Cellar", 25.0, 25.0), id(9)),
        point(9, "Hatch", 26.0, 26.0),
        lock(
            point(10, "Bird", 12.0, 31.0),
            derived_id(id(11), &[id(NEST)]),
        ),
        point(11, "Tree", 14.0, 33.0).with_instance(TREE),
        point(12, "Stone", 22.0, 2.0),
    ])
}

/// Criterion 8: with the always loaded part and any one cell in a world, the spawn gives
/// no warning, and each reference of an entity of the world holds an entity that is in the
/// world. The same holds while the units of a cell are put one by one, after each unit:
/// no component of a cell waits for a later unit.
#[test]
fn req_scene_040_each_reference_of_a_loaded_cell_holds_a_loaded_entity() {
    let town = town();
    assert!(town.cells.len() >= 4, "{} cells", town.cells.len());
    assert_eq!(town.warnings, []);
    let mut locks = 0;
    for cell in &town.cells {
        let mut world = World::new();
        world.insert_resource(registry());
        let put = |world: &mut World, into, unit: &[RuntimeEntity]| {
            let spawned = SceneSpawner::spawn_runtime_unit_reporting(world, into, unit);
            let (spawn, warnings) = spawned.expect("the unit is spawned");
            assert_eq!(warnings, [], "the unit of {}", unit[0].name);
            spawn
        };
        // The always loaded part is put whole. Its entities that are always loaded alone
        // are units of their own, and the street names the gate (REQ-SCENE-039, "A
        // component that names a later unit").
        put(&mut world, None, &town.always_loaded.entities);
        let mut spawn = None;
        for unit in cell.clone().into_units().expect("the units of the cell") {
            spawn = Some(put(&mut world, spawn, &unit));
            let named: Vec<EntityRef> = references_in(&mut world);
            assert!(named.iter().all(|it| world.contains(it.entity())));
            let ids = world.get_resource::<EntityIdMap>().expect("the map of ids");
            assert!(named
                .iter()
                .all(|it| ids.get_entity(it.id()) == Some(it.entity())));
        }
        locks += references_in(&mut world).len();
    }
    // The lock of the street in each of the cells, and the references of the cells:
    // the door, the shed, the three keys of the keeper, the cellar and the bird.
    assert_eq!(locks, town.cells.len() + 7);
}

/// Every entity that a lock or a ring of the world names.
fn references_in(world: &mut World) -> Vec<EntityRef> {
    let mut named: Vec<EntityRef> = Vec::new();
    named.extend(world.query::<&Lock>().iter(world).map(|lock| lock.key));
    let mut rings = world.query::<&Ring>();
    named.extend(rings.iter(world).flat_map(|ring| ring.keys.clone()));
    named
}
