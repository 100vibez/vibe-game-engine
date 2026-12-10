//! The table of objects and assets that are loaded later than their entity.

use std::io::Cursor;

use glam::Mat4;
use vibe_assets::gltf_loader::{GltfMesh, GltfNode, GltfPrimitive};
use vibe_assets::{AssetNames, Assets, EncodedImage, GltfScene, HdrImage};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Material, Mesh, RenderContext, RenderPipelineConfig, Skybox};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::extraction::extract_scene_data;
use crate::render::TextureSettings;

fn triangle() -> GltfScene {
    let primitive = GltfPrimitive {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: None,
        uvs: None,
        indices: Some(vec![0, 1, 2]),
        material_index: None,
    };
    let mesh = GltfMesh {
        name: None,
        primitives: vec![primitive],
    };
    let node = GltfNode {
        mesh_index: 0,
        transform: Mat4::IDENTITY.to_cols_array_2d(),
    };
    GltfScene {
        nodes: vec![node],
        meshes: vec![mesh],
        materials: Vec::new(),
        textures: Vec::new(),
    }
}

fn picture() -> EncodedImage {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 30, 30, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    EncodedImage::new(bytes).expect("a picture")
}

/// Brings the table up to date with the world, and returns the number of its objects.
fn update(state: &mut RenderState, world: &mut World) -> usize {
    compute_global_transforms(world);
    let scene = extract_scene_data(world, 1.0);
    state.update_objects(&scene.entities, Stores::of(world));
    let table = state.objects.read().expect("the table of objects");
    table.objects().len()
}

/// An entity can name an asset after the loading system of its frame ran, so the renderer
/// meets an asset that is not loaded yet. It draws the entity without it, and makes the
/// table again in the frame in which the asset is loaded, though no entity changed
/// (REQ-ASSET-005: "loaded" is the store, and the renderer makes its copy when it needs it).
#[test]
fn req_asset_005_an_asset_that_is_loaded_later_is_drawn_from_then_on() {
    let Some(context) = pollster::block_on(RenderContext::new_headless(64, 64)).ok() else {
        return;
    };
    let config = RenderPipelineConfig::default();
    let settings = TextureSettings {
        folder: None,
        ..Default::default()
    };
    let mut state = RenderState::from_context(context, config, &settings).expect("state");
    let mut world = World::new();
    world.spawn((Transform::default(), Mesh::asset("late.gltf")));
    let textured = Material {
        base_color_texture: Some("late.png".to_owned()),
        ..Default::default()
    };
    world.spawn((Transform::default(), Mesh::cube(), textured));

    // Nothing is loaded: the cube is drawn with the default texture, the model is not.
    let before = update(&mut state, &mut world);
    assert!(before > 0);
    assert!(state.objects_wait);
    assert!(state.material_bind_group_cache.is_empty());
    assert_eq!(update(&mut state, &mut world), before);
    assert!(state.objects_wait);

    let names = world.resource::<AssetNames>();
    let model = names.find::<GltfScene>("late.gltf").expect("a handle");
    let image = names.find::<EncodedImage>("late.png").expect("a handle");
    let mut models = Assets::<GltfScene>::default();
    models.insert_with_id(model.id(), triangle());
    world.insert_resource(models);
    let after_model = update(&mut state, &mut world);
    assert!(after_model > before, "the model is not drawn");
    assert!(state.objects_wait, "the texture is still missing");

    let mut images = Assets::<EncodedImage>::default();
    images.insert_with_id(image.id(), picture());
    world.insert_resource(images);
    assert_eq!(update(&mut state, &mut world), after_model);
    assert!(!state.objects_wait);
    assert_eq!(state.material_bind_group_cache.len(), 1);
}

/// The same for the picture of the sky: the built-in sky is shown until the picture is
/// loaded, and the maps of the sky are drawn again once, in the frame in which it is.
#[test]
fn req_asset_005_a_sky_picture_that_is_loaded_later_is_shown_from_then_on() {
    let Some(context) = pollster::block_on(RenderContext::new_headless(64, 64)).ok() else {
        return;
    };
    let config = RenderPipelineConfig::default();
    let mut state =
        RenderState::from_context(context, config, &TextureSettings::default()).expect("state");
    let mut world = World::new();
    world.spawn(Skybox::from_picture("late.hdr"));
    let update = |state: &mut RenderState, world: &mut World| {
        let scene = extract_scene_data(world, 1.0);
        let (device, queue) = (&state.context.device, &state.context.queue);
        let (sky, picture) = (scene.skybox.as_ref(), scene.sky_picture);
        state
            .sky
            .update((device, queue), sky, picture, Stores::of(world), None);
        state.sky.version
    };

    let before = update(&mut state, &mut world);
    assert_eq!(update(&mut state, &mut world), before);

    let names = world.resource::<AssetNames>();
    let picture = names.find::<HdrImage>("late.hdr").expect("a handle");
    let mut skies = Assets::<HdrImage>::default();
    skies.insert_with_id(picture.id(), HdrImage::new(64, 32, vec![1.0; 64 * 32 * 3]));
    world.insert_resource(skies);
    let after = update(&mut state, &mut world);
    assert_eq!(after, before + 1);
    assert_eq!(update(&mut state, &mut world), after);
}
