//! The build step joins the units that a reference goes between (REQ-SCENE-040).

use super::*;

/// Criterion 1: a door names its switch, which is a unit in another cell. The two units
/// become one. Its box holds both, and its level and its cell follow from that box. It
/// does not matter which of the two is written first.
#[test]
fn req_scene_040_two_units_with_a_reference_become_one() {
    let alone = parts(vec![
        point(1, "Door", 1.0, 1.0),
        point(3, "Stone", 3.0, 3.0),
        point(2, "Switch", 15.0, 1.0),
    ]);
    assert_eq!(
        units(&alone),
        [
            (vec![1], cell(0, 0, 0)),
            (vec![3], cell(0, 0, 0)),
            (vec![2], cell(0, 1, 0))
        ]
    );
    assert_eq!(alone.references, []);

    let joined = parts(vec![
        lock(point(1, "Door", 1.0, 1.0), id(2)),
        point(3, "Stone", 3.0, 3.0),
        point(2, "Switch", 15.0, 1.0),
    ]);

    // The box is 14 long: too long for level 0, so the unit is in a cell of level 1.
    assert_eq!(
        units(&joined),
        [(vec![1, 2], cell(1, 0, 0)), (vec![3], cell(0, 0, 0))]
    );
    let unit = &joined.units[0];
    assert_eq!((unit.root, unit.name.as_str()), (id(1), "Door"));
    assert_eq!(
        (unit.bounds.min, unit.bounds.max),
        (Vec3::new(1.0, 0.0, 1.0), Vec3::new(15.0, 0.0, 1.0))
    );
    assert_eq!(always(&joined), []);
    assert_eq!(report(&joined), [("Door", "Lock", "Switch", JOINED)]);

    // The switch is written first, and is named by the door that comes later.
    let later = parts(vec![
        point(2, "Switch", 15.0, 1.0),
        lock(point(1, "Door", 1.0, 1.0), id(2)),
    ]);
    assert_eq!(units(&later), [(vec![2, 1], cell(1, 0, 0))]);
    assert_eq!(later.units[0].root, id(2));
}

/// Criterion 2: the joining goes on until no reference goes from one unit to another. A
/// chain of three is one unit, with everything under each of them, whichever way the
/// references point.
#[test]
fn req_scene_040_a_chain_of_units_becomes_one_unit() {
    let parts = parts(vec![
        lock(point(1, "Door", 1.0, 1.0), id(2)),
        point(2, "Switch", 12.0, 1.0),
        point(5, "Lever", 1.0, 0.0).with_parent(id(2)),
        // The lamp names the switch, and the bell names the lamp.
        lock(point(3, "Lamp", 23.0, 1.0), id(2)),
        point(6, "Far", 35.0, 35.0),
        lock(point(4, "Bell", 34.0, 1.0), id(3)),
    ]);

    // From 1 to 34 on x: level 2, whose cells are 40 long.
    assert_eq!(
        units(&parts),
        [
            (vec![1, 2, 5, 3, 4], cell(2, 0, 0)),
            (vec![6], cell(0, 3, 3))
        ]
    );
    assert_eq!(
        report(&parts),
        [
            ("Door", "Lock", "Switch", JOINED),
            ("Lamp", "Lock", "Switch", JOINED),
            ("Bell", "Lock", "Lamp", JOINED)
        ]
    );
    // The door names the switch, and the switch names the well, which is written first.
    let back = super::parts(vec![
        point(1, "Well", 1.0, 1.0),
        lock(point(2, "Door", 3.0, 1.0), id(3)),
        lock(point(3, "Switch", 5.0, 1.0), id(1)),
    ]);
    assert_eq!(units(&back), [(vec![1, 2, 3], cell(0, 0, 0))]);

    let spawned: HashSet<Uuid> = (1..=6).map(id).collect();
    let in_units: Vec<Uuid> = parts
        .units
        .iter()
        .flat_map(|unit| unit.entities.clone())
        .collect();
    assert_eq!(in_units.len(), 6, "each entity is in one unit");
    assert_eq!(in_units.into_iter().collect::<HashSet<_>>(), spawned);
}

/// Criterion 3: a joined unit that is longer than a cell of the highest level is always
/// loaded, whole: each of its entities, also those under the two. The always loaded part
/// puts them into a world together.
#[test]
fn req_scene_040_a_joined_unit_that_does_not_fit_the_grid_is_always_loaded() {
    let world = built(vec![
        lock(point(1, "Door", 1.0, 1.0), id(2)),
        point(2, "Switch", 100.0, 1.0),
        point(3, "Lever", 1.0, 0.0).with_parent(id(2)),
        point(4, "Stone", 50.0, 1.0),
    ]);

    assert_eq!(units(&world.parts), [(vec![4], cell(0, 5, 0))]);
    let too_large = WhyAlwaysLoaded::JoinedTooLarge;
    assert_eq!(
        always(&world.parts),
        [(1, too_large), (2, too_large), (3, too_large)]
    );
    // Each has its own box, with what is under it.
    let switch = &world.parts.always_loaded[1];
    assert_eq!(
        (
            switch.name.as_str(),
            switch.bounds.min.x,
            switch.bounds.max.x
        ),
        ("Switch", 100.0, 101.0)
    );
    assert_eq!(report(&world.parts), [("Door", "Lock", "Switch", JOINED)]);

    assert_eq!(world.header.cells.len(), 1);
    assert_eq!(world.always_loaded.together, [(id(1), id(2))]);
    let together = world.always_loaded.into_units().expect("the units");
    assert_eq!(names_of(&together), [["Door", "Switch", "Lever"]]);
}

/// Criterion 4: a reference to an entity that is always loaded joins nothing, and is not
/// in the report.
#[test]
fn req_scene_040_a_reference_to_an_always_loaded_entity_joins_nothing() {
    let world = built(vec![
        street(1),
        lock(point(2, "Door", 1.0, 1.0), id(1)),
        lock(point(3, "Gate", 35.0, 1.0), id(1)),
    ]);

    assert_eq!(
        units(&world.parts),
        [(vec![2], cell(0, 0, 0)), (vec![3], cell(0, 3, 0))]
    );
    assert_eq!(always(&world.parts), [(1, WhyAlwaysLoaded::TooLarge)]);
    assert_eq!(world.parts.references, []);
    assert!(world.cells.iter().all(|cell| cell.together.is_empty()));
    assert_eq!(world.always_loaded.together, []);
}

/// Criterion 5: when an entity that is always loaded names an entity of a unit, the unit
/// becomes always loaded, whole, with each unit that is joined to it. Its size plays no
/// part.
#[test]
fn req_scene_040_a_unit_that_an_always_loaded_entity_names_is_always_loaded() {
    let world = built(vec![
        // The street names the fence, which is not the first unit of the joined two.
        lock(street(1), id(4)),
        point(2, "Gate", 5.0, 5.0),
        point(3, "Bar", 0.0, 1.0).with_parent(id(2)),
        lock(point(4, "Fence", 8.0, 5.0), id(2)),
        point(5, "Lamp", 7.0, 7.0),
    ]);

    assert_eq!(units(&world.parts), [(vec![5], cell(0, 0, 0))]);
    let named = WhyAlwaysLoaded::NamedByAlwaysLoaded;
    assert_eq!(
        always(&world.parts),
        [
            (1, WhyAlwaysLoaded::TooLarge),
            (2, named),
            (3, named),
            (4, named)
        ]
    );
    assert_eq!(
        report(&world.parts),
        [
            ("Street", "Lock", "Fence", MADE_ALWAYS_LOADED),
            ("Fence", "Lock", "Gate", JOINED)
        ]
    );
    let names = |part: &RuntimeScene| -> Vec<String> {
        let entities = part.entities.iter();
        entities.map(|entity| entity.name.clone()).collect()
    };
    assert_eq!(
        names(&world.always_loaded),
        ["Street", "Gate", "Bar", "Fence"]
    );
    // The fence and the gate are one unit there too, and the street is put into a world
    // with them: it names the fence (REQ-SCENE-039).
    assert_eq!(
        world.always_loaded.together,
        [(id(1), id(4)), (id(4), id(2))]
    );
    let together = world.always_loaded.clone().into_units();
    assert_eq!(
        names_of(&together.expect("the units")),
        [["Street", "Gate", "Bar", "Fence"]]
    );
}

/// Criterion 7: the report has each reference that goes out of the unit of its entity,
/// with the two entities and the component, in the order of the scene. A reference inside
/// one unit is not in it, and an entity that a component names twice is in it once.
#[test]
fn req_scene_040_the_report_has_each_reference_that_joined_units() {
    let parts = parts(vec![
        // The house names its own door, and itself.
        ring(point(1, "House", 1.0, 1.0), &[2, 1]),
        point(2, "Door", 1.0, 0.0).with_parent(id(1)),
        // The keeper has a lock and a ring that name the same house, and the ring names
        // the well twice.
        ring(lock(point(3, "Keeper", 4.0, 4.0), id(1)), &[5, 1, 5]),
        point(5, "Well", 6.0, 6.0),
    ]);

    assert_eq!(units(&parts), [(vec![1, 2, 3, 5], cell(0, 0, 0))]);
    assert_eq!(
        report(&parts),
        [
            ("Keeper", "Lock", "House", JOINED),
            ("Keeper", "Ring", "Well", JOINED),
            ("Keeper", "Ring", "House", JOINED)
        ]
    );
    let first = &parts.references[0];
    assert_eq!((first.entity_id, first.named_id), (id(3), id(1)));
}

/// Criterion 9: an id that no spawned entity of the world has joins nothing. It is the
/// warning of REQ-SCENE-022, as before: the build step gives it, and the component is not
/// in the cell. An entity that is not enabled is not spawned, so naming it is the same.
#[test]
fn req_scene_040_an_id_that_no_entity_has_joins_nothing() {
    let mut off = point(3, "Off", 30.0, 30.0);
    off.enabled = false;
    let world = built(vec![
        lock(point(1, "Door", 1.0, 1.0), id(99)),
        lock(point(2, "Gate", 15.0, 1.0), id(3)),
        off,
    ]);

    assert_eq!(
        units(&world.parts),
        [(vec![1], cell(0, 0, 0)), (vec![2], cell(0, 1, 0))]
    );
    assert_eq!(world.parts.references, []);
    let warned: Vec<(&str, &str)> = world
        .warnings
        .iter()
        .map(|warning| (warning.entity.as_str(), warning.component.as_str()))
        .collect();
    assert_eq!(warned, [("Door", "Lock"), ("Gate", "Lock")]);
    let invalid = |problem: &SpawnProblem| matches!(problem, SpawnProblem::InvalidData(_));
    assert!(world.warnings.iter().all(|it| invalid(&it.problem)));

    let mut running = World::new();
    running.insert_resource(registry());
    for cell in &world.cells {
        let spawned =
            SceneSpawner::spawn_runtime_unit_reporting(&mut running, None, &cell.entities);
        let (_, warnings) = spawned.expect("the cell is spawned");
        assert_eq!(warnings, []);
    }
    assert_eq!(running.query::<&Lock>().iter(&running).count(), 0);
}

/// An entity of an instance is named by the id that it has in the world. The unit of the
/// instance is joined like any other.
#[test]
fn req_scene_040_a_reference_to_an_entity_of_an_instance_joins_its_unit() {
    let nest = derived_id(id(2), &[id(NEST)]);
    let parts = parts(vec![
        lock(point(1, "Bird", 1.0, 1.0), nest),
        point(2, "Tree", 15.0, 1.0).with_instance(TREE),
    ]);

    let [unit] = &parts.units[..] else {
        panic!("{:?}", units(&parts));
    };
    assert_eq!(unit.cell, cell(1, 0, 0));
    assert_eq!(
        unit.entities.len(),
        4,
        "the bird, the tree, the trunk, the nest"
    );
    assert_eq!(report(&parts), [("Bird", "Lock", "Nest", JOINED)]);
}
