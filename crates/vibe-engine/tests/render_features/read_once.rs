//! REQ-ASSET-004: the file of an asset is read once, whatever uses it, and through the
//! reader of the world.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use vibe_engine::assets::AssetReader;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Material, Mesh, RenderConfig, Skybox};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::lighting::write_sky;
use crate::models::{assert_red, dull, in_folder, lit_scene, write_gltf, write_image};

/// How often each file was read.
#[derive(Clone, Default)]
struct Reads(Arc<Mutex<HashMap<PathBuf, usize>>>);

impl Reads {
    /// A reader that reads the disk and counts.
    fn reader(&self) -> AssetReader {
        let reads = self.clone();
        AssetReader::new(move |file: &Path| {
            let mut counts = reads.0.lock().expect("the count of reads");
            *counts.entry(file.to_path_buf()).or_default() += 1;
            std::fs::read(file)
        })
    }

    fn of(&self, file: &str) -> usize {
        let counts = self.0.lock().expect("the count of reads");
        counts.get(Path::new(file)).copied().unwrap_or(0)
    }
}

/// A renderer of the scene that reads its assets through a reader that counts.
fn counting(scene: &TestScene) -> Option<(HeadlessRenderer, Reads)> {
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    let reads = Reads::default();
    renderer.world_mut().insert_resource(reads.reader());
    Some((renderer, reads))
}

fn red_material() -> serde_json::Value {
    json!({"materials": [dull([0.8, 0.02, 0.02]), dull([0.8, 0.02, 0.02])]})
}

/// A model whose two materials show an image in a file next to it. Returns the model and
/// the image.
fn model_with_image(name: &str) -> (String, String) {
    let image = write_image(
        &format!("{name}_image"),
        [230, 20, 20, 255],
        [20, 20, 230, 255],
    );
    let textured = json!({"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}});
    let content = json!({
        "materials": [textured.clone(), textured],
        "textures": [{"source": 0}],
        "images": [{"uri": image.as_str()}],
    });
    let image = in_folder(&image).expect("the image is in the folder of the models");
    (write_gltf(name, content), image)
}

/// The file of the vertices of a model that `write_gltf` wrote.
fn vertices_of(model: &str) -> String {
    model.replace(".gltf", ".bin")
}

/// Criteria 1 and 2: any number of entities that name one model, however they spell its
/// path, cause one read of its file and of the file of its vertices.
#[test]
fn req_asset_004_entities_that_name_one_model_read_it_once() {
    let model = write_gltf("read_once_many", red_material());
    let other_spelling = model.replace("/read_once_many", "/./read_once_many");
    let mut scene = lit_scene();
    for (y, path) in [(1.2, &model), (-1.2, &other_spelling), (0.0, &model)] {
        let entity = scene.doc.spawn("Model").position(0.0, y, 0.0);
        let _ = entity.mesh_asset(path.as_str()).build();
    }
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    let shot = scene.shoot_with(&mut renderer, "read_once_many", 2);

    assert_red(shot.color(Vec3::new(-1.0, 1.2, 0.0)));
    assert_red(shot.color(Vec3::new(1.0, -1.2, 0.0)));
    assert_eq!(reads.of(&model), 1);
    assert_eq!(reads.of(&vertices_of(&model)), 1);
}

/// Criterion 3: a model that one entity draws with a `Material` and another without one is
/// read once. Both are drawn.
#[test]
fn req_asset_004_a_model_with_and_without_a_material_is_read_once() {
    let model = write_gltf("read_once_both", red_material());
    let mut scene = lit_scene();
    let with = scene.doc.spawn("With").position(0.0, 1.2, 0.0);
    let _ = with
        .mesh_asset(model.as_str())
        .material(matte(0.02, 0.8, 0.02))
        .build();
    let without = scene.doc.spawn("Without").position(0.0, -1.2, 0.0);
    let _ = without.mesh_asset(model.as_str()).build();
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    let shot = scene.shoot_with(&mut renderer, "read_once_both", 2);

    let green = shot.color(Vec3::new(-1.0, 1.2, 0.0));
    assert!(
        green.y > green.x + 0.2,
        "the material of the entity is not used: {green}"
    );
    assert_red(shot.color(Vec3::new(-1.0, -1.2, 0.0)));
    assert_eq!(reads.of(&model), 1);
    assert_eq!(reads.of(&vertices_of(&model)), 1);
}

/// The pictures that the file of a model names are read with the model, once, also when the
/// first entity draws the model with a `Material` and does not show them. An entity without a
/// `Material` that comes later shows them, and nothing is read again.
#[test]
fn req_asset_004_the_pictures_of_a_model_are_read_once_with_it() {
    let (model, image) = model_with_image("read_once_later");
    let mut scene = lit_scene();
    let with = scene.doc.spawn("With").position(0.0, 1.2, 0.0);
    let _ = with
        .mesh_asset(model.as_str())
        .material(matte(0.02, 0.8, 0.02))
        .build();
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    scene.shoot_with(&mut renderer, "read_once_later_before", 2);
    assert_eq!((reads.of(&model), reads.of(&image)), (1, 1));

    for y in [0.0, -1.2] {
        let place = Transform::from_position(Vec3::new(0.0, y, 0.0));
        renderer
            .world_mut()
            .spawn((place, Mesh::asset(model.as_str())));
    }
    let shot = scene.shoot_with(&mut renderer, "read_once_later", 2);
    assert_red(shot.color(Vec3::new(-1.5, -1.2, 0.0)));
    assert_eq!((reads.of(&model), reads.of(&image)), (1, 1));
    assert_eq!(reads.of(&vertices_of(&model)), 1);
}

/// Criterion 4: a picture that the file of a model names by path and that a `Material` names
/// is read once. Both show it.
#[test]
fn req_asset_004_a_picture_of_a_model_and_of_a_material_is_read_once() {
    let (model, image) = model_with_image("read_once_shared");
    let mut scene = lit_scene();
    let entity = scene.doc.spawn("Model").position(0.0, 1.2, 0.0);
    let _ = entity.mesh_asset(model.as_str()).build();
    let material = Material {
        base_color_texture: Some(image.replace("/read_once_shared", "/./read_once_shared")),
        ..matte(1.0, 1.0, 1.0)
    };
    scene.cube(Vec3::new(0.0, -1.2, 0.0), Vec3::ONE, material);
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    let shot = scene.shoot_with(&mut renderer, "read_once_shared", 2);

    // The left half of the picture is red, on the model and on the cube.
    assert_red(shot.color(Vec3::new(-1.5, 1.2, 0.0)));
    assert_red(shot.color(Vec3::new(-0.3, -1.2, 0.5)));
    assert_eq!((reads.of(&model), reads.of(&image)), (1, 1));
}

/// A texture that two materials name, however they spell its path, is read once.
#[test]
fn req_asset_004_a_texture_of_two_materials_is_read_once() {
    let texture = split_texture("read_once_texture", [230, 20, 20, 255], [230, 20, 20, 255]);
    let other_spelling = texture.replace("/read_once_texture", "//read_once_texture");
    let textured = |path: &str, roughness: f32| Material {
        base_color_texture: Some(path.to_owned()),
        roughness,
        ..matte(1.0, 1.0, 1.0)
    };
    let mut scene = lit_scene();
    scene.cube(
        Vec3::new(-1.2, 0.0, 0.0),
        Vec3::ONE,
        textured(&texture, 0.9),
    );
    scene.cube(
        Vec3::new(1.2, 0.0, 0.0),
        Vec3::ONE,
        textured(&other_spelling, 0.5),
    );
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    let shot = scene.shoot_with(&mut renderer, "read_once_texture", 2);

    assert_red(shot.color(Vec3::new(-1.2, 0.0, 0.5)));
    assert_red(shot.color(Vec3::new(1.2, 0.0, 0.5)));
    assert_eq!(reads.of(&texture), 1);
}

/// The picture of the sky is read through the reader, once.
#[test]
fn req_asset_004_the_picture_of_the_sky_is_read_once() {
    let picture = write_sky("read_once_sky.hdr");
    let mut scene = lit_scene();
    let sky = Skybox::from_picture(picture.as_str());
    scene.doc.spawn("Sky").component("Skybox", &sky).build();
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    scene.shoot_with(&mut renderer, "read_once_sky", 3);
    assert_eq!(reads.of(&picture), 1);
}

/// A file that cannot be read is asked for once, and not again in the frames after.
#[test]
fn req_asset_004_a_missing_file_is_asked_for_once() {
    let model = in_folder("read_once_missing.gltf").expect("a path");
    let texture = in_folder("read_once_missing.png").expect("a path");
    let mut scene = lit_scene();
    let _ = scene.doc.spawn("Model").mesh_asset(model.as_str()).build();
    let material = Material {
        base_color_texture: Some(texture.clone()),
        ..matte(1.0, 1.0, 1.0)
    };
    scene.cube(Vec3::ZERO, Vec3::ONE, material);
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    scene.shoot_with(&mut renderer, "read_once_missing", 3);
    assert_eq!((reads.of(&model), reads.of(&texture)), (1, 1));
}

/// REQ-ASSET-008, criteria 4 and 5: an entity whose model failed is not drawn, and one whose
/// texture failed is drawn with the default texture. The other entities are drawn.
#[test]
fn req_asset_008_a_failed_model_is_not_drawn_and_a_failed_texture_is_replaced() {
    let model = in_folder("failed_assets_missing.gltf").expect("a path");
    let texture = in_folder("failed_assets_missing.png").expect("a path");
    let mut scene = lit_scene();
    let entity = scene.doc.spawn("Model").position(-1.5, 0.0, 0.0);
    let _ = entity.mesh_asset(model.as_str()).build();
    let material = Material {
        base_color_texture: Some(texture),
        ..matte(0.8, 0.02, 0.02)
    };
    scene.cube(Vec3::new(1.5, 0.0, 0.0), Vec3::ONE, material);
    scene.cube(Vec3::new(0.0, 1.5, 0.0), Vec3::ONE, matte(0.8, 0.02, 0.02));
    let (mut renderer, _) = require_gpu!(counting(&scene));
    let shot = scene.shoot_with(&mut renderer, "failed_assets", 3);

    assert_red(shot.color(Vec3::new(1.5, 0.0, 0.5)));
    assert_red(shot.color(Vec3::new(0.0, 1.5, 0.5)));
    let (at_model, empty) = (
        shot.color(Vec3::new(-1.5, 0.0, 0.0)),
        // The sky changes with the height, so the empty place is at the same height.
        shot.color(Vec3::ZERO),
    );
    assert!(
        (at_model - empty).length() < 0.05,
        "something is drawn for the failed model: {at_model} and {empty} beside it"
    );
}

/// REQ-ASSET-008, criteria 1 and 5: a picture that begins as a picture and is damaged
/// further in is loaded first. The renderer finds the damage when it makes the texture:
/// the asset is failed after the frame, and the entity is drawn with the colour of its
/// material.
#[test]
fn req_asset_008_a_picture_that_cannot_be_decoded_fails_when_the_renderer_finds_it() {
    use vibe_engine::assets::{AssetNames, Assets, EncodedImage};

    let file = write_image("damaged", [20, 20, 230, 255], [20, 230, 20, 255]);
    let texture = in_folder(&file).expect("a path");
    let bytes = std::fs::read(&texture).expect("the picture");
    std::fs::write(&texture, &bytes[..bytes.len() * 6 / 10]).expect("a damaged picture");
    let mut scene = lit_scene();
    let material = Material {
        base_color_texture: Some(texture.clone()),
        ..matte(0.8, 0.02, 0.02)
    };
    scene.cube(Vec3::new(1.5, 0.0, 0.0), Vec3::ONE, material);
    let (mut renderer, reads) = require_gpu!(counting(&scene));
    let shot = scene.shoot_with(&mut renderer, "damaged_picture", 3);

    assert_red(shot.color(Vec3::new(1.5, 0.0, 0.5)));
    let world = renderer.world_mut();
    let handle = world
        .resource::<AssetNames>()
        .find::<EncodedImage>(&texture);
    let state = world
        .resource::<Assets<EncodedImage>>()
        .load_state(&handle.expect("a handle"));
    assert!(state.is_failed(), "the state is {state:?}");
    assert_eq!(reads.of(&texture), 1);
}
