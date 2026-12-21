//! The build of a pack of scenes reports the units of each part (REQ-SCENE-055): how many,
//! how many entities, and the trees and references of the largest. The scenes are in
//! memory, and the reports are compared with the units that a game gets from the pack.

mod kept_project;
mod town_pack;

use std::collections::HashSet;
use std::path::PathBuf;

use serde_json::json;
use uuid::Uuid;
use vibe_engine::scene::{derived_id, EntityData, RuntimeScene, SceneDocument, SceneSources};
use vibe_engine::{build_scene_pack_files, PartUnits, ScenePackSettings, UnitPart};

use town_pack::harbour::{harbour, HARBOUR, TIDE_IN, TIDE_OUT};
use town_pack::{cell, id, point, registry, scene, sources, with, worlds, Lock, Pack};
use town_pack::{MENU, TOWN};

const LEVEL: &str = "levels/level.vscene";
/// A scene of two roots, the second of which names the first.
const PAIR: &str = "props/pair.vscene";

/// An entity whose lock names the entity `key`.
fn lock(entity: EntityData, key: u128) -> EntityData {
    with(entity, "Lock", json!({ "key": id(key) }))
}

fn child(number: u128, name: &str, parent: u128) -> EntityData {
    point(number, name, 0.0, 0.0).with_parent(id(parent))
}

/// The sources of the town pack, with the pair and the level of a test.
fn with_level(entities: Vec<EntityData>) -> SceneSources {
    let pair = vec![
        point(31, "Post", 0.0, 0.0),
        lock(point(32, "Sign", 0.0, 0.0), 31),
    ];
    sources(vec![
        (PAIR, scene("Pair", pair)),
        (LEVEL, scene("Level", entities)),
    ])
}

/// The units of the level made of `entities`, built as a scene.
fn units_of(entities: Vec<EntityData>) -> PartUnits {
    let from = with_level(entities);
    let pack = Pack::build(&[LEVEL], ScenePackSettings::default(), &from).expect("the pack");
    let [units] = <[PartUnits; 1]>::try_from(pack.report.units).expect("one part");
    assert_eq!((units.scene.as_str(), units.entry.as_str()), (LEVEL, LEVEL));
    assert_eq!(units.part, UnitPart::Scene);
    units
}

/// The number of units, of entities, and of entities in the largest unit.
fn counts(units: &PartUnits) -> (usize, usize, usize) {
    (units.units, units.entities, units.largest)
}

/// The names of the roots of the largest unit, each with the entities of its tree.
fn roots(units: &PartUnits) -> Vec<(String, usize)> {
    let largest = units.largest_unit.as_ref().expect("a largest unit");
    let roots = largest.roots.iter();
    roots
        .map(|root| (root.entity.name.clone(), root.tree))
        .collect()
}

/// The names of each reference that joins trees of the largest unit: the entity that names,
/// the entity named, and the roots of their trees.
fn joins(units: &PartUnits) -> Vec<[String; 4]> {
    let largest = units.largest_unit.as_ref().expect("a largest unit");
    let name = |id: Uuid| {
        let root = largest.roots.iter().find(|root| root.entity.id == id);
        root.expect("a root of the unit").entity.name.clone()
    };
    let joins = largest.joins.iter().map(|join| {
        let (from, to) = (join.from.name.clone(), join.to.name.clone());
        [from, to, name(join.from_root), name(join.to_root)]
    });
    joins.collect()
}

fn names<const N: usize>(names: [&str; N]) -> [String; N] {
    names.map(str::to_owned)
}

/// Criteria 1 to 3: each part of the pack, the scenes and the parts of the worlds, has
/// the units that a game gets from it, in the order of the names in the pack.
#[test]
fn req_scene_055_each_part_has_the_units_of_the_runtime() {
    let from = sources(vec![(HARBOUR, harbour())]);
    let pack = Pack::build(&[MENU], worlds(&[TOWN, HARBOUR]), &from).expect("the pack");
    let reader = pack.reader();

    let cells: usize = pack
        .report
        .worlds
        .iter()
        .map(|w| w.header.cells.len())
        .sum();
    assert_eq!(
        pack.report.units.len(),
        1 + 2 + cells,
        "the menu, two always, the cells"
    );
    let entries: Vec<&str> = pack.report.units.iter().map(|u| u.entry.as_str()).collect();
    assert!(entries.is_sorted(), "{entries:?}");
    for units in &pack.report.units {
        let bytes = reader.read(&units.entry).expect("the part is in the pack");
        let part = RuntimeScene::from_bytes(&bytes).expect("a runtime scene");
        let ids: HashSet<Uuid> = part.entities.iter().map(|entity| entity.id).collect();
        let is_root = |parent: Option<Uuid>| parent.is_none_or(|parent| !ids.contains(&parent));
        let entities = part.entities.len();
        let runtime = part.into_units().expect("the units");
        let largest = runtime.iter().map(Vec::len).max().unwrap_or(0);
        assert_eq!(
            counts(units),
            (runtime.len(), entities, largest),
            "{}",
            units.entry
        );
        let Some(unit) = runtime.iter().find(|unit| unit.len() == largest) else {
            assert_eq!(units.largest_unit, None);
            continue;
        };
        let expected = unit.iter().filter(|entity| is_root(entity.parent));
        let expected: Vec<Uuid> = expected.map(|entity| entity.id).collect();
        let reported = units
            .largest_unit
            .as_ref()
            .expect("a largest unit")
            .roots
            .iter();
        let reported: Vec<Uuid> = reported.map(|root| root.entity.id).collect();
        assert_eq!(reported, expected, "{}", units.entry);
    }
}

/// Criterion 1: an empty scene gives three zeros.
#[test]
fn req_scene_055_an_empty_scene_gives_three_zeros() {
    let units = units_of(Vec::new());

    assert_eq!(counts(&units), (0, 0, 0));
    assert_eq!(units.largest_unit, None);
}

/// Criteria 2 and 3: a deep tree is one unit, with its root; an entity that is not
/// enabled is left out with what is under it.
#[test]
fn req_scene_055_a_deep_tree_is_one_unit_and_a_disabled_entity_counts_zero() {
    let mut off = child(5, "Off", 4);
    off.enabled = false;
    let entities = vec![
        point(1, "Top", 0.0, 0.0),
        child(2, "Two", 1),
        child(3, "Three", 2),
        child(4, "Four", 3),
        off,
        child(6, "Under off", 5),
        point(7, "Alone", 0.0, 0.0),
    ];
    let units = units_of(entities);

    assert_eq!(counts(&units), (2, 5, 4));
    assert_eq!(roots(&units), [("Top".to_owned(), 4)]);
    assert!(joins(&units).is_empty());
}

/// Criteria 2 and 3: references in a chain join three trees into one unit, each named
/// once, with each reference in the order of the part.
#[test]
fn req_scene_055_a_chain_of_references_joins_three_trees() {
    let entities = vec![
        lock(point(1, "A", 0.0, 0.0), 3),
        child(2, "Under A", 1),
        lock(point(3, "B", 0.0, 0.0), 4),
        point(4, "C", 0.0, 0.0),
        point(5, "Alone", 0.0, 0.0),
    ];
    let units = units_of(entities);

    assert_eq!(counts(&units), (2, 5, 4));
    let expected = [
        ("A".to_owned(), 2),
        ("B".to_owned(), 1),
        ("C".to_owned(), 1),
    ];
    assert_eq!(roots(&units), expected);
    assert_eq!(
        joins(&units),
        [names(["A", "B", "A", "B"]), names(["B", "C", "B", "C"])]
    );
}

/// Criteria 2 and 3: a reference from a child joins its tree; two trees that name each
/// other are one unit, and each reference is given.
#[test]
fn req_scene_055_a_cycle_of_references_is_one_unit() {
    let entities = vec![
        point(1, "A", 0.0, 0.0),
        lock(child(2, "Under A", 1), 3),
        lock(point(3, "B", 0.0, 0.0), 1),
    ];
    let units = units_of(entities);

    assert_eq!(counts(&units), (1, 3, 3));
    assert_eq!(roots(&units), [("A".to_owned(), 2), ("B".to_owned(), 1)]);
    assert_eq!(
        joins(&units),
        [
            names(["Under A", "B", "A", "B"]),
            names(["B", "A", "B", "A"])
        ]
    );
}

/// Criteria 2 and 3: a tree of the level names the post of two instances of one scene.
/// The two posts have one name; their ids on the way, from the id of their instance, tell
/// them apart.
#[test]
fn req_scene_055_two_instances_are_told_apart() {
    let post_of = |instance| json!({ "key": derived_id(id(instance), &[id(31)]) });
    let entities = vec![
        point(1, "Left", 0.0, 0.0).with_instance(PAIR),
        point(2, "Right", 0.0, 0.0).with_instance(PAIR),
        with(point(3, "Gate", 0.0, 0.0), "Lock", post_of(1)),
        with(child(4, "Latch", 3), "Lock", post_of(2)),
    ];
    let units = units_of(entities);

    assert_eq!(counts(&units), (1, 8, 8));
    let expected = [("Left", 3), ("Right", 3), ("Gate", 2)].map(|(n, t)| (n.to_owned(), t));
    assert_eq!(roots(&units), expected);
    let largest = units.largest_unit.as_ref().expect("a largest unit");
    let [to_left, to_right] = largest.joins.as_slice() else {
        panic!("two joins: {:?}", largest.joins);
    };
    assert_eq!(
        (to_left.to.name.as_str(), to_right.to.name.as_str()),
        ("Post", "Post")
    );
    assert_eq!(to_left.to.source_ids, [id(1), id(31)]);
    assert_eq!(to_right.to.source_ids, [id(2), id(31)]);
    assert_eq!((to_left.to_root, to_right.to_root), (id(1), id(2)));
    assert_eq!(
        to_left.from.source_ids,
        Vec::<Uuid>::new(),
        "the gate is in the level"
    );
}

/// Criteria 1 to 3: a parent that is always loaded does not join the trees of a cell; two
/// trees that are always loaded and joined are one unit; two layers at the same place
/// are two parts.
#[test]
fn req_scene_055_the_parts_of_a_world() {
    let always = |entity| with(entity, "AlwaysLoaded", json!({}));
    let mut world = harbour();
    world
        .entities
        .push(always(lock(point(8, "Bell", 1.0, 1.0), 9)));
    world.entities.push(always(point(9, "Rope", 1.0, 1.0)));
    let from = sources(vec![(HARBOUR, world)]);
    let pack = Pack::build(&[], worlds(&[HARBOUR]), &from).expect("the pack");
    let part = |part: UnitPart| {
        let found = pack.report.units.iter().find(|units| units.part == part);
        found.expect("the part").clone()
    };

    let joined = part(UnitPart::AlwaysLoaded);
    assert_eq!(
        counts(&joined),
        (2, 3, 2),
        "the docks, and the bell with its rope"
    );
    assert_eq!(joins(&joined), [names(["Bell", "Rope", "Bell", "Rope"])]);
    let layers = pack.report.worlds[0].header.layers.clone();
    let layer = |name: &str| layers.iter().position(|layer| layer == name);
    let place = |name| layer(name).and_then(|place| u32::try_from(place).ok());
    let at_quay = |name| UnitPart::Cell {
        cell: cell(0, 0, 0),
        layer: place(name),
    };
    let tide_in = part(at_quay(TIDE_IN));
    assert_eq!(
        counts(&tide_in),
        (1, 2, 2),
        "the ship with its mast, without the docks"
    );
    assert_eq!(roots(&tide_in), [("Ship".to_owned(), 2)]);
    assert_eq!(roots(&part(at_quay(TIDE_OUT))), [("Wreck".to_owned(), 1)]);
    let in_no_layer = part(UnitPart::Cell {
        cell: cell(0, 0, 0),
        layer: None,
    });
    assert_eq!(in_no_layer.largest_unit.map(|u| u.roots.len()), Some(1));
}

/// Criterion 4: the writer and the files give the same report. A unit of 2,000 entities
/// does not stop a build that stops for warnings.
#[test]
fn req_scene_055_the_files_give_the_report_of_the_writer_and_size_never_stops_a_build() {
    let mut entities = vec![point(1, "Big", 0.0, 0.0)];
    entities.extend((2..=2000).map(|number| child(number, "Part", 1)));
    let from = with_level(entities);
    let strict = || ScenePackSettings {
        warnings_are_errors: true,
        ..worlds(&[HARBOUR])
    };
    let from = with_harbour(from);
    let names = [MENU, LEVEL];

    let writer = Pack::build(&names, strict(), &from).expect("a large unit stops no build");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scene_055_files");
    std::fs::create_dir_all(&folder).expect("the folder");
    let (pack, index) = (folder.join("scenes.vpack"), folder.join("scenes.vidx"));
    let files = build_scene_pack_files(&names, &from, &registry(), strict(), &pack, &index);

    assert_eq!(files.expect("the files").units, writer.report.units);
    let level = writer
        .report
        .units
        .iter()
        .find(|units| units.entry == LEVEL);
    assert_eq!(counts(level.expect("the level")), (1, 2000, 2000));
}

/// The sources of `from`, with the harbour.
fn with_harbour(from: SceneSources) -> SceneSources {
    let harbour = harbour();
    SceneSources::new(move |path| match path {
        HARBOUR => Ok(harbour.clone()),
        _ => from.read(path),
    })
}

/// Criterion 5: scenes kept from an earlier build, and scenes built again on purpose, give
/// the units of a build from nothing, as the tests of REQ-SCENE-030 check for every build
/// (`kept_project`). So does a build after a reference changed only in the source of an
/// instance.
#[test]
fn req_scene_055_kept_scenes_give_the_units_of_a_build_from_nothing() {
    use kept_project::{entity, Project, GROVE, LEVELS, TWO};
    let project = Project::new("scene_055_kept");
    let mut registry = kept_project::registry();
    registry.register::<Lock>("Lock");
    let stone_names = |key: u128| {
        move |grove: &mut SceneDocument| {
            grove
                .entities
                .retain(|entity| entity.id != id(22) && entity.id != id(23));
            grove.entities.push(lock(entity(22, "Stone"), key));
            grove.entities.push(entity(23, "Pebble"));
        }
    };
    project.change(GROVE, stone_names(21));
    let first = project.build(&LEVELS, &registry);
    project.build_checked(&LEVELS, &registry, "nothing changed");
    let mut every = project.settings();
    every.build_every_scene = true;
    let again = project
        .build_with(&LEVELS, &registry, every)
        .expect("built again");
    again.assert_same_as(&first, "every scene built again");

    project.change(GROVE, stone_names(23));
    let built = project.build_checked(&LEVELS, &registry, "the reference changed");

    assert_eq!(built, [TWO]);
    let two = |built: &kept_project::Built| {
        let found = built.report.units.iter().find(|units| units.entry == TWO);
        found.expect("the second level").clone()
    };
    // The instance is one tree, under the entity of the instance: its references join
    // nothing, and the second level is one unit before and after.
    let after = project.build(&LEVELS, &registry);
    assert_eq!(counts(&two(&first)), (1, 5, 5));
    assert_eq!(two(&after), two(&first));
}

/// The yard of the example in the guide (`docs/scenes/scene-driven-games.md`): a house with
/// a door and a window, and a shed with a key, which the lock of the door names or not.
fn yard(locked: bool) -> Vec<EntityData> {
    let door = child(2, "Door", 1);
    let door = if locked { lock(door, 5) } else { door };
    vec![
        point(1, "House", 0.0, 0.0),
        door,
        child(3, "Window", 1),
        point(4, "Shed", 0.0, 0.0),
        child(5, "Key", 4),
    ]
}

/// Criterion 7: the example of the guide gives the two trees, the reference that joins
/// them, and the sizes before and after the reference is removed.
#[test]
fn req_scene_055_the_example_of_the_guide() {
    let locked = units_of(yard(true));
    let open = units_of(yard(false));

    assert_eq!(counts(&locked), (1, 5, 5));
    assert_eq!(
        roots(&locked),
        [("House".to_owned(), 3), ("Shed".to_owned(), 2)]
    );
    assert_eq!(joins(&locked), [names(["Door", "Key", "House", "Shed"])]);
    assert_eq!(counts(&open), (2, 5, 3));
    assert_eq!(roots(&open), [("House".to_owned(), 3)]);
    assert!(joins(&open).is_empty());
}
