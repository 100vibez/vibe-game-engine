//! What the engine adds to the boxes of the entities of a world (REQ-SCENE-033): the box
//! of a model file, read through the reader of assets, and the box of a collider.

mod asset_files;

use asset_files::{base64, Files};
use glam::Vec3;
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::assets::AssetRoot;
use vibe_engine::prelude::*;
use vibe_engine::scene::{
    AxisBox, ComponentData, EntityBoxes, EntityData, SceneDocument, SceneError, SceneSources,
};
use vibe_engine::{component_registry, model_boxes};

const ROOT: &str = "game";
const ARROW: &str = "models/arrow.gltf";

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

fn scene(entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new("Yard");
    scene.entities = entities;
    scene
}

/// A model of one triangle with the corners (0, 0, 0), (1, 0, 0) and (0, 2, 0). The file
/// places it twice: as it is, and moved by 3 on z and made twice as large.
fn arrow() -> Vec<u8> {
    let positions: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.0];
    let buffer: Vec<u8> = positions
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    let uri = format!("data:application/octet-stream;base64,{}", base64(&buffer));
    let model = json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": buffer.len(), "uri": uri}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
             "min": [0.0, 0.0, 0.0], "max": [1.0, 2.0, 0.0]},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "nodes": [
            {"mesh": 0},
            {"mesh": 0, "translation": [0.0, 0.0, 3.0], "scale": [2.0, 2.0, 2.0]},
        ],
        "scenes": [{"nodes": [0, 1]}],
        "scene": 0,
    });
    model.to_string().into_bytes()
}

/// The files of a game under its asset root.
fn files() -> Files {
    let files = Files::default();
    files.write(&format!("{ROOT}/{ARROW}"), arrow());
    files.write(
        &format!("{ROOT}/models/broken.gltf"),
        b"{ not a model".to_vec(),
    );
    files
}

fn boxes(scene: &SceneDocument, files: &Files) -> Result<EntityBoxes, SceneError> {
    let models = model_boxes(&AssetRoot::new(ROOT), &files.reader());
    EntityBoxes::of(
        scene,
        &SceneSources::files(),
        &component_registry(),
        &models,
    )
}

#[track_caller]
fn assert_box(found: Option<AxisBox>, min: [f32; 3], max: [f32; 3]) {
    let found = found.expect("the entity has a box");
    let (min, max) = (Vec3::from(min), Vec3::from(max));
    let near = found.min.abs_diff_eq(min, 1e-4) && found.max.abs_diff_eq(max, 1e-4);
    assert!(near, "the box is {found:?}, and not {min:?} to {max:?}");
}

fn model(number: u128, file: &str, transform: Transform) -> EntityData {
    with(
        entity(number, "Model", transform),
        "Mesh",
        json!({ "source": { "Asset": file } }),
    )
}

/// Criteria 3 and 9: the box of a model holds its meshes where the file places them, with
/// the transform of the entity applied. The file is read through the reader of assets,
/// against the asset root, once for a build.
#[test]
fn req_scene_033_a_model_file_has_the_box_of_its_meshes() {
    let files = files();
    let large = Transform::from_xyz(10.0, 0.0, 0.0).with_scale(Vec3::splat(2.0));
    let yard = scene(vec![
        model(1, ARROW, Transform::default()),
        model(2, "./models//arrow.gltf", large),
    ]);

    let boxes = boxes(&yard, &files).expect("the boxes");

    // The second placement of the file reaches (2, 4, 3).
    assert_box(boxes.of_entity(id(1)), [0.0, 0.0, 0.0], [2.0, 4.0, 3.0]);
    assert_box(boxes.of_entity(id(2)), [10.0, 0.0, 0.0], [14.0, 8.0, 6.0]);
    assert_eq!(
        files.reads_of("game/models/arrow.gltf"),
        2,
        "one read for each spelling"
    );
}

/// Criterion 9: a model that is not there, and one that is not a model, stop the build
/// with an error that names the scene, the entity and the file.
#[test]
fn req_scene_033_a_model_file_that_cannot_be_read_stops_the_build() {
    for file in ["models/none.gltf", "models/broken.gltf"] {
        let yard = scene(vec![model(7, file, Transform::default())]);

        let error = boxes(&yard, &files());

        let Err(SceneError::Model(error)) = error else {
            panic!("not the error of a model: {error:?}");
        };
        let named = (error.scene.as_str(), error.entity, error.name.as_str());
        assert_eq!(named, ("Yard", id(7), "Model"));
        assert_eq!(error.file, file);
        assert!(!error.error.is_empty());
    }
}

/// Criterion 5: the box holds the shape of a collider, for each shape, and the collider
/// moves and scales with its entity. The data leaves out the fields that have a default.
#[test]
fn req_scene_033_a_collider_has_the_box_of_its_shape() {
    let collider = |number: u128, shape: Value| {
        with(
            entity(number, "Body", Transform::default()),
            "Collider",
            json!({ "shape": shape }),
        )
    };
    let corners = json!([[0.0, 0.0, 0.0], [4.0, 1.0, 0.0], [0.0, -2.0, 5.0]]);
    let moved = Transform::from_xyz(0.0, 10.0, 0.0).with_scale(Vec3::splat(3.0));
    let ball = json!({ "shape": { "Sphere": { "radius": 1.0 } } });
    let yard = scene(vec![
        collider(1, json!({ "Box": { "half_extents": [1.0, 2.0, 3.0] } })),
        collider(2, json!({ "Sphere": { "radius": 2.0 } })),
        collider(
            3,
            json!({ "Capsule": { "half_height": 1.0, "radius": 0.5 } }),
        ),
        collider(
            4,
            json!({ "Cylinder": { "half_height": 1.0, "radius": 0.5 } }),
        ),
        collider(5, json!({ "Cone": { "half_height": 2.0, "radius": 1.5 } })),
        collider(6, json!({ "ConvexHull": { "points": corners } })),
        collider(
            7,
            json!({ "TriMesh": { "vertices": corners, "indices": [[0, 1, 2]] } }),
        ),
        with(entity(8, "Moved", moved), "Collider", ball),
        collider(9, json!({ "ConvexHull": { "points": [] } })),
    ]);

    let boxes = boxes(&yard, &files()).expect("the boxes");

    assert_box(boxes.of_entity(id(1)), [-1.0, -2.0, -3.0], [1.0, 2.0, 3.0]);
    assert_box(boxes.of_entity(id(2)), [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]);
    assert_box(boxes.of_entity(id(3)), [-0.5, -1.5, -0.5], [0.5, 1.5, 0.5]);
    assert_box(boxes.of_entity(id(4)), [-0.5, -1.0, -0.5], [0.5, 1.0, 0.5]);
    assert_box(boxes.of_entity(id(5)), [-1.5, -2.0, -1.5], [1.5, 2.0, 1.5]);
    assert_box(boxes.of_entity(id(6)), [0.0, -2.0, 0.0], [4.0, 1.0, 5.0]);
    assert_box(boxes.of_entity(id(7)), [0.0, -2.0, 0.0], [4.0, 1.0, 5.0]);
    assert_box(boxes.of_entity(id(8)), [-3.0, 7.0, -3.0], [3.0, 13.0, 3.0]);
    // A shape without a point adds nothing.
    assert_box(boxes.of_entity(id(9)), [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
}

/// Criterion 8, with the types of the engine: the box of an entity holds its mesh, its
/// collider and its light, and the box with everything under it holds those of a child.
#[test]
fn req_scene_033_the_box_holds_mesh_collider_and_light() {
    let light = serde_json::to_value(PointLight::new(Vec3::ONE, 2.0)).expect("a light");
    let wide = json!({ "shape": { "Box": { "half_extents": [5.0, 0.1, 0.1] } } });
    let post = with(entity(1, "Post", Transform::default()), "Collider", wide);
    let post = with(post, "Mesh", json!({ "source": { "Primitive": "Cube" } }));
    let lamp = with(
        entity(2, "Lamp", Transform::from_xyz(0.0, 6.0, 0.0)),
        "PointLight",
        light,
    );
    let yard = scene(vec![post, lamp.with_parent(id(1))]);

    let boxes = boxes(&yard, &files()).expect("the boxes");

    assert_box(boxes.of_entity(id(1)), [-5.0, -0.5, -0.5], [5.0, 0.5, 0.5]);
    assert_box(
        boxes.with_everything_under(id(1)),
        [-5.0, -0.5, -2.0],
        [5.0, 8.0, 2.0],
    );
}

#[test]
fn req_scene_050_bounds_include_a_placed_shape_and_a_collider_only_model() {
    let mut at = Transform::from_xyz(5., 0., 0.).with_scale(Vec3::new(2., 1., 1.));
    at.rotation = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let box_entity = with(
        entity(1, "Placed box", at),
        "Collider",
        json!({
            "shape": {"Box":{"half_extents":[0.5,0.25,0.125]}},
            "local_position":[1.,0.,0.], "local_rotation_degrees":[0.,0.,90.]
        }),
    );
    let model_entity = with(
        entity(2, "Collider model", Transform::default()),
        "Collider",
        json!({
            "shape": {"ModelTriMesh": {"model": ARROW}},
            "local_position": [10.,0.,0.]
        }),
    );
    let yard = scene(vec![box_entity, model_entity]);
    let found = boxes(&yard, &files()).expect("placed geometry");
    assert_box(
        found.of_entity(id(1)),
        [4.875, -1., -2.25],
        [5.125, 1., -1.75],
    );
    assert_box(found.of_entity(id(2)), [10., 0., 0.], [12., 4., 3.]);
}

#[test]
fn req_scene_050_a_missing_collider_only_model_is_a_build_error() {
    for offset in [json!([0., 0., 0.]), json!([2., 3., 4.])] {
        let yard = scene(vec![with(
            entity(7, "Collider model", Transform::default()),
            "Collider",
            json!({
                "shape":{"ModelTriMesh":{"model":"models/none.gltf"}}, "local_position":offset
            }),
        )]);
        let Err(SceneError::Model(error)) = boxes(&yard, &files()) else {
            panic!("missing collider model accepted");
        };
        assert_eq!(error.file, "models/none.gltf");
        assert_eq!(error.entity, id(7));
        assert_eq!(error.scene, "Yard");
        let source = SceneSources::new(move |_| Ok(yard.clone()));
        let settings = vibe_engine::ScenePackSettings {
            models: Some(model_boxes(&AssetRoot::new(ROOT), &files().reader())),
            ..Default::default()
        };
        let result = vibe_engine::build_scene_pack(
            &["Yard.vscene"],
            &source,
            &component_registry(),
            settings,
            std::io::Cursor::new(Vec::new()),
            Vec::new(),
        );
        let error = result.expect_err("ordinary scene pack must also refuse the model");
        assert!(error.to_string().contains("models/none.gltf"), "{error}");
    }
}
