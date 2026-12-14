//! The units and the cells of a world (REQ-SCENE-034). The grid of the tests has cells of
//! 10, 20 and 40 units.

use std::collections::HashSet;

use glam::Vec3;
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::Transform;
use vibe_renderer::PointLight;
use vibe_scene::{
    derived_id, AlwaysLoadedEntity, AxisBox, Cell, ComponentData, ComponentRegistry, EntityData,
    GridSettings, ModelBoxes, SceneDocument, SceneError, SceneSources, Unit, WhyAlwaysLoaded,
    WorldParts,
};

const TREE: &str = "props/tree.vscene";
const TRUNK: u128 = 11;
const NEST: u128 = 12;

const GRID: GridSettings = GridSettings {
    cell_side: 10.0,
    levels: 3,
};

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn entity(number: u128, name: &str, transform: Transform) -> EntityData {
    let mut entity = EntityData::with_id(id(number), name);
    entity.transform = transform;
    entity
}

fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

fn at(x: f32, z: f32) -> Transform {
    Transform::from_xyz(x, 0.0, z)
}

/// An entity with nothing, at a place on the ground.
fn point(number: u128, x: f32, z: f32) -> EntityData {
    entity(number, "Point", at(x, z))
}

/// A cube with its middle at a place on the ground, and with the given lengths on x, y
/// and z.
fn block(number: u128, x: f32, z: f32, lengths: [f32; 3]) -> EntityData {
    let block = entity(number, "Block", at(x, z).with_scale(Vec3::from(lengths)));
    with(block, "Mesh", json!({ "source": { "Primitive": "Cube" } }))
}

fn scene(entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new("World");
    scene.entities = entities;
    scene
}

/// A tree: a trunk with a nest under it.
fn sources() -> SceneSources {
    SceneSources::new(|path| {
        if path != TREE {
            return Err(SceneError::Io(std::io::ErrorKind::NotFound.into()));
        }
        let mut tree = SceneDocument::new("Tree");
        let nest = entity(NEST, "Nest", Transform::from_xyz(0.0, 2.0, 0.0));
        tree.entities = vec![
            block(TRUNK, 0.0, 0.0, [1.0, 4.0, 1.0]),
            nest.with_parent(id(TRUNK)),
        ];
        Ok(tree)
    })
}

fn parts_in(scene: &SceneDocument, grid: GridSettings) -> Result<WorldParts, SceneError> {
    let registry = ComponentRegistry::with_builtins();
    let models = ModelBoxes::new(|file| Err(format!("{file} is not there")));
    WorldParts::of(scene, &sources(), &registry, &models, grid)
}

fn parts(entities: Vec<EntityData>) -> WorldParts {
    parts_in(&scene(entities), GRID).expect("the parts of the world")
}

fn cell(level: u32, x: i32, z: i32) -> Cell {
    Cell { level, x, z }
}

/// The unit of a root.
#[track_caller]
fn unit(parts: &WorldParts, root: u128) -> &Unit {
    let found = parts.units.iter().find(|unit| unit.root == id(root));
    found.expect("the entity is the root of a unit")
}

/// The roots of the units, and the entities that are always loaded, as numbers.
fn roots(parts: &WorldParts) -> (Vec<u128>, Vec<u128>) {
    let units = parts.units.iter().map(|unit| unit.root.as_u128()).collect();
    let always = parts.always_loaded.iter();
    (
        units,
        always.map(|entity| entity.entity.as_u128()).collect(),
    )
}

/// Criterion 2: each level has cells of twice the side of the level under it, and the
/// defaults are those that the documentation of the settings states.
#[test]
fn req_scene_034_each_level_has_cells_of_twice_the_side() {
    assert_eq!(
        [0, 1, 2].map(|level| GRID.side_of(level)),
        [10.0, 20.0, 40.0]
    );
    let default = GridSettings::default();
    assert_eq!((default.cell_side, default.levels), (128.0, 4));
    assert_eq!(default.side_of(3), 1024.0);
}

/// Criteria 1 and 6: the level of a unit is the lowest whose cells are at least as long as
/// the longer side of its box on x and z. The height plays no part.
#[test]
fn req_scene_034_the_level_follows_the_longer_side_on_the_ground() {
    let parts = parts(vec![
        block(1, 5.0, 5.0, [1.0, 1.0, 1.0]),
        block(2, 5.0, 5.0, [10.0, 1.0, 1.0]),
        block(3, 5.0, 5.0, [10.5, 1.0, 1.0]),
        block(4, 5.0, 5.0, [1.0, 1.0, 20.0]),
        block(5, 5.0, 5.0, [3.0, 1.0, 21.0]),
        block(6, 5.0, 5.0, [40.0, 1.0, 40.0]),
        block(7, 5.0, 5.0, [1.0, 5000.0, 1.0]),
        point(8, 5.0, 5.0),
    ]);

    let levels: Vec<u32> = (1..=8).map(|root| unit(&parts, root).cell.level).collect();
    assert_eq!(levels, [0, 0, 1, 1, 2, 2, 0, 0]);
    assert!(parts.always_loaded.is_empty());
}

/// Criterion 7: the cell is the one that holds the centre of the box. A centre on a border
/// is in the cell with the larger coordinate, and a coordinate under zero has cells of its
/// own.
#[test]
fn req_scene_034_the_cell_holds_the_centre_of_the_box() {
    let parts = parts(vec![
        point(1, 0.0, 0.0),
        point(2, 9.99, 25.0),
        point(3, 10.0, 30.0),
        point(4, -0.5, -10.0),
        point(5, -10.0, -10.01),
        block(6, -1.0, 39.0, [15.0, 1.0, 1.0]),
        block(7, 20.0, -20.0, [30.0, 1.0, 1.0]),
        // The box reaches from 8 to 14 on x, so its centre is at 11.
        block(8, 11.0, 0.0, [6.0, 1.0, 1.0]),
    ]);

    let cells: Vec<Cell> = (1..=8).map(|root| unit(&parts, root).cell).collect();
    let wanted = [
        cell(0, 0, 0),
        cell(0, 0, 2),
        cell(0, 1, 3),
        cell(0, -1, -1),
        cell(0, -1, -2),
        cell(1, -1, 1),
        cell(2, 0, -1),
        cell(0, 1, 0),
    ];
    assert_eq!(cells, wanted);
}

/// Criteria 3 to 5: an entity that fits is a unit with every entity under it. One that
/// does not fit is always loaded, alone, and the entities under it are looked at in the
/// same way.
#[test]
fn req_scene_034_an_entity_that_does_not_fit_is_always_loaded_alone() {
    let parts = parts(vec![
        // A region with two houses far apart. One has a door with a handle, and a window.
        point(1, 0.0, 0.0),
        block(2, 5.0, 5.0, [4.0, 4.0, 4.0]).with_parent(id(1)),
        block(3, 500.0, 5.0, [4.0, 4.0, 4.0]).with_parent(id(1)),
        point(4, 0.25, 0.0).with_parent(id(2)),
        point(5, 0.0, 0.25).with_parent(id(4)),
        point(6, -0.25, 0.0).with_parent(id(2)),
        // A country over a region over a village, of which only the village fits.
        point(10, 0.0, 0.0),
        point(11, 0.0, 0.0).with_parent(id(10)),
        point(12, 900.0, 900.0).with_parent(id(10)),
        point(13, 0.0, 0.0).with_parent(id(11)),
        point(14, 0.0, 300.0).with_parent(id(11)),
        block(15, 3.0, 3.0, [2.0, 2.0, 2.0]).with_parent(id(13)),
    ]);

    assert_eq!(roots(&parts), (vec![2, 3, 13, 14, 12], vec![1, 10, 11]));
    // The house is at (5, 5) and its door is a quarter of its length further: at (6, 5).
    // An entity comes after the one that it is under, and before the next one beside it.
    assert_eq!(unit(&parts, 2).entities, [id(2), id(4), id(5), id(6)]);
    assert_eq!(unit(&parts, 13).entities, [id(13), id(15)]);
    assert_eq!(unit(&parts, 3).cell, cell(0, 50, 0));
    for always in &parts.always_loaded {
        assert_eq!(always.why, WhyAlwaysLoaded::TooLarge);
    }
    let region = &parts.always_loaded[0];
    assert_eq!(
        (region.name.as_str(), region.bounds.max.x),
        ("Point", 502.0)
    );
}

/// Criterion 4: an entity that does not fit and has nothing under it is always loaded, and
/// so is a light whose range is longer than a cell.
#[test]
fn req_scene_034_a_large_entity_with_nothing_under_it_is_always_loaded() {
    let light = serde_json::to_value(PointLight::new(Vec3::ONE, 25.0)).expect("a light");
    let parts = parts(vec![
        block(1, 0.0, 0.0, [41.0, 1.0, 1.0]),
        with(point(2, 0.0, 0.0), "PointLight", light),
        block(3, 0.0, 0.0, [f32::INFINITY, 1.0, 1.0]),
    ]);

    assert_eq!(roots(&parts), (vec![], vec![1, 2, 3]));
}

/// Criterion 7: an entity so far away that the grid has no cell for it is always loaded,
/// and no two units share a cell by accident.
#[test]
fn req_scene_034_an_entity_out_of_the_grid_is_always_loaded() {
    let parts = parts(vec![
        point(1, 1.0e30, 0.0),
        point(2, 0.0, f32::NEG_INFINITY),
    ]);

    assert!(parts.units.is_empty());
    let why: Vec<WhyAlwaysLoaded> = parts
        .always_loaded
        .iter()
        .map(|entity| entity.why)
        .collect();
    assert_eq!(why, [WhyAlwaysLoaded::OutOfTheGrid; 2]);
}

/// Criteria 5 and 8: every entity that is spawned is in exactly one unit or is always
/// loaded, also the entities of an instance. An entity of a unit has the entity over it in
/// the same unit, and the entity over a unit is always loaded.
#[test]
fn req_scene_034_every_entity_is_in_one_place() {
    let mut shed = block(30, 2.0, 2.0, [1.0, 1.0, 1.0]);
    shed.enabled = false;
    let world = scene(vec![
        point(1, 0.0, 0.0),
        point(2, 5.0, 5.0).with_parent(id(1)).with_instance(TREE),
        point(3, 300.0, 5.0).with_parent(id(1)).with_instance(TREE),
        point(4, 55.0, 55.0).with_instance(TREE),
        shed,
        point(31, 0.0, 0.0).with_parent(id(30)),
    ]);
    let parts = parts_in(&world, GRID).expect("the parts");

    let in_units: Vec<Uuid> = parts
        .units
        .iter()
        .flat_map(|unit| unit.entities.clone())
        .collect();
    let always: Vec<Uuid> = parts
        .always_loaded
        .iter()
        .map(|entity| entity.entity)
        .collect();
    let all: HashSet<Uuid> = in_units.iter().chain(&always).copied().collect();
    // The region, three trees of three entities each. The shed and what is under it are
    // not enabled.
    assert_eq!((in_units.len(), always.len(), all.len()), (9, 1, 10));
    assert_eq!(always, [id(1)]);
    let tree = unit(&parts, 4);
    let (trunk, nest) = (
        derived_id(id(4), &[id(TRUNK)]),
        derived_id(id(4), &[id(NEST)]),
    );
    assert_eq!(tree.entities, [id(4), trunk, nest]);
    assert_eq!(tree.cell, cell(0, 5, 5));
    // The trunk is 4 high, from -2 to 2 on y. The nest is under it, at 2 of its lengths: 8.
    let wanted = AxisBox {
        min: Vec3::new(54.5, -2.0, 54.5),
        max: Vec3::new(55.5, 8.0, 55.5),
    };
    assert_eq!(tree.bounds, wanted);
    assert!(!all.contains(&id(30)) && !all.contains(&id(31)));
}

/// Criterion 9: the result has each unit with its box, its level and its cell, and each
/// entity that is always loaded with the reason and its box.
#[test]
fn req_scene_034_the_result_says_where_each_unit_is_and_why_an_entity_is_always_loaded() {
    let parts = parts(vec![
        block(1, 15.0, -5.0, [12.0, 2.0, 4.0]),
        block(2, 0.0, 0.0, [100.0, 2.0, 4.0]),
    ]);

    let wanted = Unit {
        root: id(1),
        name: "Block".to_owned(),
        entities: vec![id(1)],
        bounds: AxisBox {
            min: Vec3::new(9.0, -1.0, -7.0),
            max: Vec3::new(21.0, 1.0, -3.0),
        },
        cell: cell(1, 0, -1),
        layer: None,
    };
    assert_eq!(parts.units, [wanted]);
    let large = AlwaysLoadedEntity {
        entity: id(2),
        name: "Block".to_owned(),
        bounds: AxisBox {
            min: Vec3::new(-50.0, -1.0, -2.0),
            max: Vec3::new(50.0, 1.0, 2.0),
        },
        why: WhyAlwaysLoaded::TooLarge,
    };
    assert_eq!(parts.always_loaded, [large]);
    assert_eq!(parts.grid, GRID);
}

/// Criterion 2: the side and the number of levels are settings. With other settings the
/// same scene has other units.
#[test]
fn req_scene_034_the_grid_is_a_setting() {
    let world = scene(vec![
        point(1, 0.0, 0.0),
        point(2, 15.0, 0.0).with_parent(id(1)),
        point(3, 60.0, 0.0).with_parent(id(1)),
    ]);
    let with = |cell_side: f32, levels: u32| {
        let parts = parts_in(&world, GridSettings { cell_side, levels }).expect("the parts");
        let cells: Vec<Cell> = parts.units.iter().map(|unit| unit.cell).collect();
        (roots(&parts), cells)
    };

    // The box of the region is 60 long.
    assert_eq!(
        with(10.0, 3),
        ((vec![2, 3], vec![1]), vec![cell(0, 1, 0), cell(0, 6, 0)])
    );
    assert_eq!(with(10.0, 4), ((vec![1], vec![]), vec![cell(3, 0, 0)]));
    assert_eq!(with(64.0, 1), ((vec![1], vec![]), vec![cell(0, 0, 0)]));
    assert_eq!(
        with(4.0, 1),
        ((vec![2, 3], vec![1]), vec![cell(0, 3, 0), cell(0, 15, 0)])
    );
}

/// A grid that cannot be used is an error, and so is a scene that is not valid.
#[test]
fn req_scene_034_a_grid_that_cannot_be_used_is_an_error() {
    let world = scene(vec![point(1, 0.0, 0.0)]);
    for (cell_side, levels) in [
        (0.0, 3),
        (-10.0, 3),
        (f32::NAN, 3),
        (f32::INFINITY, 3),
        (10.0, 0),
    ] {
        let parts = parts_in(&world, GridSettings { cell_side, levels });
        assert!(
            matches!(parts, Err(SceneError::Grid(_))),
            "{cell_side} {levels}: {parts:?}"
        );
    }

    let orphan = scene(vec![point(1, 0.0, 0.0).with_parent(id(77))]);
    let parts = parts_in(&orphan, GRID);
    assert!(
        matches!(parts, Err(SceneError::DanglingParent { .. })),
        "{parts:?}"
    );
}

/// Criterion 10: the same input and settings give the same units and cells, with the same
/// bits in their boxes.
#[test]
fn req_scene_034_the_same_input_gives_the_same_parts() {
    let world = || {
        scene(vec![
            point(1, 0.0, 0.0),
            block(2, 5.3, -7.1, [4.7, 4.0, 3.3]).with_parent(id(1)),
            point(3, 300.0, 5.0).with_parent(id(1)).with_instance(TREE),
            block(4, -33.3, 71.9, [18.0, 1.0, 2.0]),
        ])
    };
    let bits = |parts: &WorldParts| -> Vec<[u32; 3]> {
        let boxes = parts
            .units
            .iter()
            .flat_map(|unit| [unit.bounds.min, unit.bounds.max]);
        boxes
            .map(|corner| corner.to_array().map(f32::to_bits))
            .collect()
    };

    let first = parts_in(&world(), GRID).expect("the parts");
    let second = parts_in(&world(), GRID).expect("the parts");

    assert_eq!(first, second);
    assert_eq!(bits(&first), bits(&second));
    assert_eq!(first.units.len(), 3);
}
