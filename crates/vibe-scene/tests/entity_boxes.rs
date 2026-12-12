//! The box around each entity of a scene (REQ-SCENE-033).

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
use std::sync::{Arc, Mutex};

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_core::{App, CorePlugin, GlobalTransform, Transform};
use vibe_renderer::{PointLight, SpotLight};
use vibe_scene::{
    derived_id, AxisBox, ComponentData, ComponentRegistry, EntityBoxes, EntityData, EntityIdMap,
    Extent, ModelBoxes, SceneDocument, SceneError, SceneSources, SceneSpawner,
};

const TREE: &str = "props/tree.vscene";
const HOUSE: &str = "models/house.glb";

const GROUND: u128 = 1;
const CRATE: u128 = 2;
const NAIL: u128 = 3;
const LAMP: u128 = 4;
const MILL: u128 = 5;
const BLADE: u128 = 6;
const HUB: u128 = 7;
const OAK: u128 = 20;
const TRUNK: u128 = 11;
const NEST: u128 = 12;

/// A component type of a game that says its box.
#[derive(Serialize, Deserialize)]
struct Alarm {
    heard_within: f32,
}
vibe_core::component!(Alarm);

/// A component type of a game that says nothing about a box.
#[derive(Serialize, Deserialize)]
struct Health {
    current: u32,
}
vibe_core::component!(Health);

fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<Alarm>("Alarm");
    registry.extent::<Alarm>(|alarm| Some(Extent::Around(alarm.heard_within)));
    registry.register::<Health>("Health");
    registry
}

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

fn cube(entity: EntityData) -> EntityData {
    with(entity, "Mesh", json!({ "source": { "Primitive": "Cube" } }))
}

fn model(entity: EntityData, file: &str) -> EntityData {
    with(entity, "Mesh", json!({ "source": { "Asset": file } }))
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

fn scene(entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new("Town");
    scene.id = id(1000);
    scene.entities = entities;
    scene
}

/// A tree: a trunk that is a tall cube, and an empty nest on it.
fn tree() -> SceneDocument {
    let trunk = at(0.0, 1.0, 0.0).with_scale(Vec3::new(1.0, 2.0, 1.0));
    let trunk = cube(entity(TRUNK, "Trunk", trunk));
    let nest = entity(NEST, "Nest", at(0.0, 1.0, 0.0)).with_parent(id(TRUNK));
    let mut tree = SceneDocument::new("Tree");
    tree.entities = vec![trunk, nest];
    tree
}

fn sources() -> SceneSources {
    SceneSources::new(|path| match path {
        TREE => Ok(tree()),
        _ => Err(SceneError::Io(std::io::ErrorKind::NotFound.into())),
    })
}

/// A town. The ground is moved and scaled, and has a crate with a nail and a lamp. The
/// mill is turned, and has a long blade and a hub. The oak is an instance of the tree.
/// The crate is written before the ground that it is under.
fn town() -> SceneDocument {
    let light = serde_json::to_value(PointLight::new(Vec3::ONE, 4.0)).expect("a light");
    let turned = Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2));
    let long = at(1.0, 0.0, 0.0).with_scale(Vec3::new(4.0, 1.0, 1.0));
    scene(vec![
        cube(entity(CRATE, "Crate", at(1.0, 0.0, 0.0))).with_parent(id(GROUND)),
        entity(
            GROUND,
            "Ground",
            at(10.0, 0.0, 0.0).with_scale(Vec3::splat(2.0)),
        ),
        entity(NAIL, "Nail", at(0.0, 6.0, 0.0)).with_parent(id(CRATE)),
        with(entity(LAMP, "Lamp", at(0.0, 3.0, 0.0)), "PointLight", light).with_parent(id(GROUND)),
        entity(MILL, "Mill", turned),
        cube(entity(BLADE, "Blade", long)).with_parent(id(MILL)),
        entity(HUB, "Hub", at(0.0, 2.0, 3.0)).with_parent(id(MILL)),
        entity(OAK, "Oak", at(100.0, 0.0, 50.0)).with_instance(TREE),
    ])
}

/// Model files that are not there.
fn no_models() -> ModelBoxes {
    ModelBoxes::new(|file| Err(format!("{file} is not there")))
}

fn boxes(scene: &SceneDocument) -> EntityBoxes {
    EntityBoxes::of(scene, &sources(), &registry(), &no_models()).expect("the boxes")
}

fn a_box(min: [f32; 3], max: [f32; 3]) -> AxisBox {
    AxisBox {
        min: Vec3::from(min),
        max: Vec3::from(max),
    }
}

#[track_caller]
fn assert_box(found: Option<AxisBox>, min: [f32; 3], max: [f32; 3]) {
    let found = found.expect("the entity has a box");
    let wanted = a_box(min, max);
    let near = found.min.abs_diff_eq(wanted.min, 1e-4) && found.max.abs_diff_eq(wanted.max, 1e-4);
    assert!(near, "the box is {found:?}, and not {wanted:?}");
}

/// Criteria 2 and 3: the transforms of the entity and of every entity over it are applied
/// to a mesh, for a parent that is moved and scaled, and for one that is turned.
#[test]
fn req_scene_033_a_mesh_has_its_box_in_the_world() {
    let boxes = boxes(&town());

    // The ground is at x 10 with scale 2, so the crate is at x 12 with a side of 2.
    assert_box(
        boxes.of_entity(id(CRATE)),
        [11.0, -1.0, -1.0],
        [13.0, 1.0, 1.0],
    );
    // A quarter turn around y brings x to -z: the blade is at z -1 and is long on z.
    assert_box(
        boxes.of_entity(id(BLADE)),
        [-0.5, -0.5, -3.0],
        [0.5, 0.5, 1.0],
    );
}

/// Criterion 3: each shape of the engine has the box of its mesh. A cube that is turned an
/// eighth has the box around its turned corners.
#[test]
fn req_scene_033_each_shape_of_the_engine_has_its_box() {
    let shape = |number: u128, shape: Value| {
        with(
            entity(number, "Shape", at(0.0, 0.0, 0.0)),
            "Mesh",
            json!({ "source": { "Primitive": shape } }),
        )
    };
    let eighth = Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_4));
    let boxes = boxes(&scene(vec![
        shape(1, json!("Cube")),
        shape(2, json!("Plane")),
        shape(3, json!({ "Sphere": { "subdivisions": 16 } })),
        shape(4, json!({ "Capsule": { "radius": 0.5, "height": 2.0 } })),
        shape(5, json!({ "Cylinder": { "radius": 2.0, "height": 1.0 } })),
        cube(entity(6, "Turned", eighth)),
    ]));

    assert_box(boxes.of_entity(id(1)), [-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
    assert_box(boxes.of_entity(id(2)), [-0.5, 0.0, -0.5], [0.5, 0.0, 0.5]);
    assert_box(boxes.of_entity(id(3)), [-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
    assert_box(boxes.of_entity(id(4)), [-0.5, -1.5, -0.5], [0.5, 1.5, 0.5]);
    assert_box(boxes.of_entity(id(5)), [-2.0, -0.5, -2.0], [2.0, 0.5, 2.0]);
    let half = 0.5 * 2.0_f32.sqrt();
    assert_box(
        boxes.of_entity(id(6)),
        [-half, -0.5, -half],
        [half, 0.5, half],
    );
}

/// Criterion 2: an entity of a source is placed by the transform of its instance, and has
/// its derived id.
#[test]
fn req_scene_033_an_entity_of_an_instance_has_its_box_in_the_world() {
    let boxes = boxes(&town());

    let trunk = derived_id(id(OAK), &[id(TRUNK)]);
    assert_box(
        boxes.of_entity(trunk),
        [99.5, 0.0, 49.5],
        [100.5, 2.0, 50.5],
    );
    assert!(
        boxes.of_entity(id(TRUNK)).is_none(),
        "the id of the source is no entity"
    );
}

/// Criterion 4: the box of a light holds the ball of its range, which the scale of the
/// entity does not change.
#[test]
fn req_scene_033_a_light_has_the_box_of_its_range() {
    let spot = SpotLight {
        range: 5.0,
        ..SpotLight::default()
    };
    let spot = serde_json::to_value(spot).expect("a light");
    let mut town = town();
    let place = at(1.0, 2.0, 3.0).with_scale(Vec3::splat(10.0));
    town.entities
        .push(with(entity(30, "Spot", place), "SpotLight", spot));
    let boxes = boxes(&town);

    // The lamp is under the ground, at (10, 6, 0), with a range of 4.
    assert_box(
        boxes.of_entity(id(LAMP)),
        [6.0, 2.0, -4.0],
        [14.0, 10.0, 4.0],
    );
    assert_box(boxes.of_entity(id(30)), [-4.0, -3.0, -2.0], [6.0, 7.0, 8.0]);
}

/// Criterion 6: an entity whose components add nothing has a box with no size at its
/// position. That holds for no component, for a type that says nothing, for a name that is
/// not registered and for data that its type cannot read.
#[test]
fn req_scene_033_an_entity_with_nothing_has_a_box_with_no_size() {
    let mut town = town();
    let place = at(7.0, 8.0, 9.0);
    town.entities.extend([
        with(entity(30, "Hero", place), "Health", json!({ "current": 5 })),
        with(entity(31, "Bird", place), "Wings", json!({ "span": 2 })),
        with(entity(32, "Broken", place), "Mesh", json!({ "source": 5 })),
    ]);
    let boxes = boxes(&town);

    assert_box(
        boxes.of_entity(id(GROUND)),
        [10.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
    );
    for number in [30, 31, 32] {
        assert_eq!(
            boxes.of_entity(id(number)),
            Some(AxisBox::at(place.position))
        );
    }
}

/// Criterion 6, against the running engine: the position of an entity with nothing is the
/// position that the engine gives the spawned entity, under parents that are moved, turned
/// and scaled and inside an instance.
#[test]
fn req_scene_033_the_position_is_the_one_of_the_spawned_entity() {
    let town = town();
    let boxes = boxes(&town);
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.world_mut().insert_resource(sources());
    SceneSpawner::spawn(app.world_mut(), &town).expect("the town is spawned");
    app.update();

    let nest = derived_id(id(OAK), &[id(NEST)]);
    for empty in [id(GROUND), id(NAIL), id(MILL), id(HUB), id(OAK), nest] {
        let ids = app.world().resource::<EntityIdMap>();
        let spawned = ids.get_entity(empty).expect("the entity is spawned");
        let place = app
            .world()
            .get::<GlobalTransform>(spawned)
            .expect("its place");
        let found = boxes.of_entity(empty).expect("its box");
        assert!(
            found.min.abs_diff_eq(place.position(), 1e-4),
            "{found:?} {place:?}"
        );
        assert_eq!(found.min, found.max);
    }
}

/// Criterion 7: a component type of a game gives the box of its entity in its
/// registration, and the box of an entity holds what each of its components adds.
#[test]
fn req_scene_033_a_type_of_a_game_gives_a_box() {
    let alarm = with(
        entity(30, "Alarm", at(0.0, 10.0, 0.0)),
        "Alarm",
        json!({ "heard_within": 3.0 }),
    );
    let both = cube(with(
        entity(31, "Both", at(50.0, 0.0, 0.0)),
        "Alarm",
        json!({ "heard_within": 0.25 }),
    ));
    let boxes = boxes(&scene(vec![alarm, both]));

    assert_box(boxes.of_entity(id(30)), [-3.0, 7.0, -3.0], [3.0, 13.0, 3.0]);
    // The small ball is inside the cube.
    assert_box(
        boxes.of_entity(id(31)),
        [49.5, -0.5, -0.5],
        [50.5, 0.5, 0.5],
    );
}

/// Criterion 8: the box of an entity with everything under it holds its own box and the
/// boxes of the entities under it, to any depth. The box of the entity alone stays.
#[test]
fn req_scene_033_the_box_with_everything_under_it() {
    let boxes = boxes(&town());

    // The nail is under the crate, at (12, 12, 0).
    assert_box(
        boxes.of_entity(id(NAIL)),
        [12.0, 12.0, 0.0],
        [12.0, 12.0, 0.0],
    );
    assert_box(
        boxes.with_everything_under(id(CRATE)),
        [11.0, -1.0, -1.0],
        [13.0, 12.0, 1.0],
    );
    assert_box(
        boxes.of_entity(id(CRATE)),
        [11.0, -1.0, -1.0],
        [13.0, 1.0, 1.0],
    );
    // The ground: its own point, the crate with the nail, and the lamp.
    assert_box(
        boxes.with_everything_under(id(GROUND)),
        [6.0, -1.0, -4.0],
        [14.0, 12.0, 4.0],
    );
    assert_eq!(
        boxes.with_everything_under(id(NAIL)),
        boxes.of_entity(id(NAIL))
    );
    // The oak: its own point, and the trunk with the nest of its source.
    assert_box(
        boxes.with_everything_under(id(OAK)),
        [99.5, 0.0, 49.5],
        [100.5, 3.0, 50.5],
    );
    assert!(boxes.with_everything_under(id(99)).is_none());
}

/// Criterion 9, in this crate: the box of a model comes from the caller, in the space of
/// the model, and the transform of the entity is applied. Each model is asked for once.
#[test]
fn req_scene_033_a_model_has_the_box_that_the_caller_gives() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&asked);
    let models = ModelBoxes::new(move |file| {
        noted.lock().expect("the list").push(file.to_owned());
        Ok(a_box([-1.0, 0.0, -2.0], [1.0, 3.0, 2.0]))
    });
    let large = at(0.0, 0.0, 20.0).with_scale(Vec3::splat(3.0));
    let houses = scene(vec![
        model(entity(1, "House", large), HOUSE),
        model(entity(2, "Second", at(40.0, 0.0, 0.0)), HOUSE),
    ]);

    let boxes = EntityBoxes::of(&houses, &sources(), &registry(), &models).expect("the boxes");

    assert_box(boxes.of_entity(id(1)), [-3.0, 0.0, 14.0], [3.0, 9.0, 26.0]);
    assert_box(boxes.of_entity(id(2)), [39.0, 0.0, -2.0], [41.0, 3.0, 2.0]);
    assert_eq!(*asked.lock().expect("the list"), [HOUSE]);
}

/// Criterion 9: a model that cannot be read stops the build, and the error names the
/// scene, the entity and the file.
#[test]
fn req_scene_033_a_model_that_cannot_be_read_is_an_error() {
    let mut town = town();
    town.entities
        .push(model(entity(30, "House", at(0.0, 0.0, 0.0)), HOUSE));

    let error = EntityBoxes::of(&town, &sources(), &registry(), &no_models());

    let Err(SceneError::Model(error)) = error else {
        panic!("not the error of a model: {error:?}");
    };
    let named = (error.scene.as_str(), error.entity, error.name.as_str());
    assert_eq!(named, ("Town", id(30), "House"));
    assert_eq!(error.file, HOUSE);
    assert_eq!(error.error, "models/house.glb is not there");
}

/// Criterion 10: an entity that is not enabled, and every entity under it, has no box,
/// and the box of the entity over it does not hold it. Its model is not asked for.
#[test]
fn req_scene_033_an_entity_that_is_not_enabled_has_no_box() {
    let mut town = town();
    let mut shed = model(entity(30, "Shed", at(500.0, 0.0, 0.0)), HOUSE).with_parent(id(GROUND));
    shed.enabled = false;
    let tool = cube(entity(31, "Tool", at(0.0, 0.0, 0.0))).with_parent(id(30));
    town.entities.extend([shed, tool]);

    let with_shed = boxes(&town);

    assert!(with_shed.of_entity(id(30)).is_none() && with_shed.of_entity(id(31)).is_none());
    assert!(with_shed.with_everything_under(id(30)).is_none());
    let without = boxes(&self::town());
    assert_eq!(with_shed, without);
    assert_eq!(
        with_shed.len(),
        10,
        "eight entities of the town and two of the tree"
    );
}

/// Criterion 11: the same input gives the same boxes, bit for bit.
#[test]
fn req_scene_033_the_same_input_gives_the_same_bits() {
    let bits = |boxes: &EntityBoxes, entity: Uuid| {
        let alone = boxes.of_entity(entity).expect("a box");
        let whole = boxes.with_everything_under(entity).expect("a box");
        [alone.min, alone.max, whole.min, whole.max]
            .map(|corner| corner.to_array().map(f32::to_bits))
    };
    let (first, second) = (boxes(&town()), boxes(&town()));

    let trunk = derived_id(id(OAK), &[id(TRUNK)]);
    for number in [
        id(GROUND),
        id(CRATE),
        id(NAIL),
        id(LAMP),
        id(MILL),
        id(BLADE),
        id(OAK),
        trunk,
    ] {
        assert_eq!(bits(&first, number), bits(&second, number));
    }
}

/// The errors of the spawner come first: a scene that is not valid has no boxes.
#[test]
fn req_scene_033_a_scene_that_is_not_valid_has_no_boxes() {
    let orphan = entity(1, "Orphan", at(0.0, 0.0, 0.0)).with_parent(id(77));
    let missing = entity(2, "Missing", at(0.0, 0.0, 0.0)).with_instance("props/none.vscene");

    let dangling = EntityBoxes::of(&scene(vec![orphan]), &sources(), &registry(), &no_models());
    let no_source = EntityBoxes::of(&scene(vec![missing]), &sources(), &registry(), &no_models());

    assert!(
        matches!(dangling, Err(SceneError::DanglingParent { .. })),
        "{dangling:?}"
    );
    assert!(
        matches!(no_source, Err(SceneError::Instance { .. })),
        "{no_source:?}"
    );
}
