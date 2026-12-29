//! The copies of the renderer leave with the asset (REQ-ASSET-010, criterion 2).

use std::io::Cursor;
use std::time::Duration;

use glam::Mat4;
use vibe_assets::{AssetNames, Assets, EncodedImage, HdrImage, Model};
use vibe_assets::{MeshInModel, MeshPart, ModelNode};
use vibe_core::ecs::{Entity, World};
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Material, Mesh};

use super::RenderState;
use crate::asset_loading::{ModelImages, Named, Stores};
use crate::asset_uses::{AssetUses, StoresMut};
use crate::render::extraction::extract_scene_data;
use crate::render::test_gpu::headless;
use crate::render::TextureSettings;

const MODEL: &str = "triangle.gltf";
const PICTURE: &str = "red.png";

fn triangle() -> Model {
    let primitive = MeshPart {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: None,
        uvs: None,
        second_uvs: None,
        indices: Some(vec![0, 1, 2]),
        material_index: None,
    };
    let mesh = MeshInModel {
        name: None,
        parts: vec![primitive],
    };
    let node = ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d());
    Model {
        nodes: vec![node],
        clips: Vec::new(),
        meshes: vec![mesh],
        materials: Vec::new(),
        textures: Vec::new(),
        picture_settings: Default::default(),
        level_sizes: Vec::new(),
        emissive_luminance: 1.0,
    }
}

fn picture() -> EncodedImage {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 30, 30, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    EncodedImage::new(bytes).expect("a picture")
}

fn state() -> Option<RenderState> {
    let context = headless(64, 64)?;
    let settings = TextureSettings {
        folder: None,
        ..Default::default()
    };
    Some(RenderState::from_context(context, Default::default(), &settings).expect("state"))
}

/// Does what a frame does for the table of objects.
fn update(state: &mut RenderState, world: &mut World) {
    compute_global_transforms(world);
    let scene = extract_scene_data(world, (1, 1));
    state.bring_objects_up_to_date(&scene, Stores::of(world));
}

/// A model and a cube with a texture.
fn spawn(world: &mut World) -> [Entity; 2] {
    let material = Material {
        base_color_texture: Some(PICTURE.to_owned()),
        ..Default::default()
    };
    let model = world.spawn((Transform::default(), Mesh::asset(MODEL)));
    let cube = world.spawn((Transform::default(), Mesh::cube(), material));
    [model, cube]
}

fn named(world: &World) -> [Named; 2] {
    let names = world.resource::<AssetNames>();
    let model = names.find::<Model>(MODEL).expect("a handle");
    let image = names.find::<EncodedImage>(PICTURE).expect("a handle");
    [Named::Model(model.id()), Named::Image(image.id())]
}

/// Puts the data of the two assets into the stores, as loading does.
fn load(world: &mut World) {
    let [model, image] = named(world);
    let mut models = world.remove_resource::<Assets<Model>>();
    let mut images = world.remove_resource::<Assets<EncodedImage>>();
    let models_mut = models.get_or_insert_with(Default::default);
    let images_mut = images.get_or_insert_with(Default::default);
    models_mut.insert_with_id(model.id(), triangle());
    images_mut.insert_with_id(image.id(), picture());
    world.insert_resource(models.expect("the models"));
    world.insert_resource(images.expect("the pictures"));
}

/// Ends the one use of each of the two assets, and removes them with the code of the
/// removal system and a wait of zero.
fn remove(world: &mut World) {
    let mut uses = world.remove_resource::<AssetUses>().unwrap_or_default();
    let mut models = world.remove_resource::<Assets<Model>>().expect("them");
    let mut images = world
        .remove_resource::<Assets<EncodedImage>>()
        .expect("them");
    for named in named(world) {
        uses.begin(named);
        uses.end(named, Duration::ZERO);
    }
    let mut stores = StoresMut {
        models: &mut models,
        images: &mut images,
        skies: &mut Assets::<HdrImage>::default(),
        fonts: &mut Assets::default(),
        sounds: &mut Assets::default(),
        streams: &mut Assets::default(),
        sheets: &mut Assets::default(),
        tiles: &mut Assets::default(),
        surfaces: &mut Assets::default(),
        descriptions: &mut Assets::default(),
        model_images: &mut ModelImages::default(),
    };
    assert_eq!(
        uses.remove_unused(Duration::ZERO, Duration::ZERO, &mut stores),
        2
    );
    world.insert_resource(uses);
    world.insert_resource(models);
    world.insert_resource(images);
}

/// What the renderer keeps of the two assets: models, textures, bytes of textures and bind
/// groups of materials.
fn copies(state: &RenderState) -> (usize, usize, usize, usize) {
    (
        state.models.len(),
        state.textures.count(),
        state.textures.bytes(),
        state.material_bind_group_cache.len(),
    )
}

#[test]
fn req_asset_010_the_renderer_frees_the_copies_of_a_removed_asset() {
    let Some(mut state) = state() else {
        return;
    };
    state.wait_for_copies();
    let mut world = World::new();
    let entities = spawn(&mut world);
    update(&mut state, &mut world);
    load(&mut world);
    update(&mut state, &mut world);
    let (models, textures, bytes, bind_groups) = copies(&state);
    assert_eq!((models, textures, bind_groups), (1, 1, 1));
    assert!(bytes > 0);

    // The entities go. The assets are still in the stores, so the copies stay.
    for entity in entities {
        world.despawn(entity);
    }
    update(&mut state, &mut world);
    assert_eq!(copies(&state), (1, 1, bytes, 1));

    remove(&mut world);
    update(&mut state, &mut world);
    assert_eq!(copies(&state), (0, 0, 0, 0));

    // Used again and loaded again: the copies are made again.
    spawn(&mut world);
    load(&mut world);
    update(&mut state, &mut world);
    assert_eq!(copies(&state), (1, 1, bytes, 1));
}

/// An asset can be removed while a thread makes its copy. The frame that takes the copy
/// drops it.
#[test]
fn req_asset_010_a_copy_of_a_removed_asset_is_not_taken() {
    let Some(mut state) = state() else {
        return;
    };
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    let entities = spawn(&mut world);
    update(&mut state, &mut world);
    load(&mut world);
    update(&mut state, &mut world);
    assert_eq!(state.pending_copies(), 2, "threads make the two copies");

    for entity in entities {
        world.despawn(entity);
    }
    remove(&mut world);
    for _ in 0..5000 {
        update(&mut state, &mut world);
        if state.pending_copies() == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.pending_copies(), 0);
    assert_eq!(copies(&state), (0, 0, 0, 0));
    assert!(!state.textures.is_making_any());
    assert!(state.copies.models.is_empty());
}

mod store_changes;
