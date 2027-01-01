//! The table of objects, assets that are loaded later than their entity, and copies that
//! threads make.

use std::io::Cursor;
use std::time::Duration;

use glam::{Mat4, Vec3};
use vibe_assets::{AssetNames, Assets, EncodedImage, HdrImage, Model};
use vibe_assets::{MeshInModel, MeshPart, ModelNode};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Material, Mesh, RenderConfig, Skybox};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::extraction::extract_scene_data;
use crate::render::test_gpu::headless;
use crate::render::TextureSettings;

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

/// Does what a frame does for the table of objects: takes finished copies and brings the
/// table up to date with the world. Returns the number of objects in the table.
fn update(state: &mut RenderState, world: &mut World) -> usize {
    compute_global_transforms(world);
    let scene = extract_scene_data(world, (1, 1));
    state.bring_objects_up_to_date(&scene, Stores::of(world));
    let table = state.objects.read().expect("the table of objects");
    table.objects().len()
}

fn state() -> Option<RenderState> {
    let context = headless(64, 64)?;
    let config = RenderConfig::default();
    let settings = TextureSettings {
        folder: None,
        ..Default::default()
    };
    Some(RenderState::from_context(context, config, &settings).expect("state"))
}

fn textured(picture: &str) -> Material {
    Material {
        base_color_texture: Some(picture.to_owned()),
        ..Default::default()
    }
}

/// An entity can name an asset after the loading system of its frame ran, so the renderer
/// meets an asset that is not loaded yet. It draws the entity without it, and makes the
/// table again in the frame in which the asset is loaded, though no entity changed
/// (REQ-ASSET-005: "loaded" is the store, and the renderer makes its copy when it needs it).
///
/// The renderer waits for its copies here, as `HeadlessRenderer` does.
#[test]
fn req_asset_005_an_asset_that_is_loaded_later_is_drawn_from_then_on() {
    let Some(mut state) = state() else {
        return;
    };
    state.wait_for_copies();
    let mut world = World::new();
    world.spawn((Transform::default(), Mesh::asset("late.gltf")));
    world.spawn((Transform::default(), Mesh::cube(), textured("late.png")));

    // Nothing is loaded: the cube is drawn with the default texture, the model is not.
    let before = update(&mut state, &mut world);
    assert!(before > 0);
    assert!(state.copies.waits.is_waiting());
    assert!(state.material_bind_group_cache.is_empty());
    assert_eq!(update(&mut state, &mut world), before);
    assert!(state.copies.waits.is_waiting());

    let names = world.resource::<AssetNames>();
    let model = names.find::<Model>("late.gltf").expect("a handle");
    let image = names.find::<EncodedImage>("late.png").expect("a handle");
    let mut models = Assets::<Model>::default();
    models.insert_with_id(model.id(), triangle());
    world.insert_resource(models);
    let after_model = update(&mut state, &mut world);
    assert!(after_model > before, "the model is not drawn");
    assert!(
        state.copies.waits.is_waiting(),
        "the texture is still missing"
    );

    let mut images = Assets::<EncodedImage>::default();
    images.insert_with_id(image.id(), picture());
    world.insert_resource(images);
    assert_eq!(update(&mut state, &mut world), after_model);
    assert!(!state.copies.waits.is_waiting());
    assert_eq!(state.material_bind_group_cache.len(), 1);
    assert_eq!(state.pending_copies(), 0);
}

/// REQ-ASSET-009, criteria 1, 4 and 5, for the copies of the renderer: threads make them
/// and frames go on. With a budget of zero a frame takes one finished copy. An entity is
/// drawn without its asset until the copy is taken.
#[test]
fn req_asset_009_a_frame_takes_one_finished_copy_with_a_budget_of_zero() {
    let Some(mut state) = state() else {
        return;
    };
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    world.spawn((Transform::default(), Mesh::asset("now.gltf")));
    let pictures = ["a.png", "b.png", "c.png"];
    for name in pictures {
        world.spawn((Transform::default(), Mesh::cube(), textured(name)));
    }
    // The handles are made when the world is read. Every asset is loaded before a frame.
    extract_scene_data(&mut world, (1, 1));
    let names = world.resource::<AssetNames>();
    let model = names.find::<Model>("now.gltf").expect("a handle");
    let mut models = Assets::<Model>::default();
    models.insert_with_id(model.id(), triangle());
    let mut images = Assets::<EncodedImage>::default();
    for name in pictures {
        let image = names.find::<EncodedImage>(name).expect("a handle");
        images.insert_with_id(image.id(), picture());
    }
    world.insert_resource(models);
    world.insert_resource(images);

    // The frame that asks for the copies does not wait for them.
    let cubes = update(&mut state, &mut world);
    assert!(cubes > 0);
    assert_eq!(state.pending_copies(), 4);
    let mut missing = state.missing_copies(&world);
    missing.sort();
    assert_eq!(missing, ["a.png", "b.png", "c.png", "now.gltf"]);
    assert!(state.material_bind_group_cache.is_empty());

    let mut pending = 4;
    for _ in 0..5000 {
        std::thread::sleep(Duration::from_millis(1));
        update(&mut state, &mut world);
        let left = state.pending_copies();
        assert!(pending - left <= 1, "a frame took more than one copy");
        pending = left;
        if pending == 0 {
            break;
        }
    }
    assert_eq!(pending, 0, "the threads did not finish the copies");
    assert!(state.missing_copies(&world).is_empty());
    assert!(
        update(&mut state, &mut world) > cubes,
        "the model is not drawn"
    );
    assert_eq!(state.material_bind_group_cache.len(), pictures.len());
    assert!(!state.copies.waits.is_waiting());
}

/// The same for the picture of the sky: the built-in sky is shown until the picture is
/// loaded, and the maps of the sky are drawn again once, in the frame in which it is.
#[test]
fn req_asset_005_a_sky_picture_that_is_loaded_later_is_shown_from_then_on() {
    let Some(context) = headless(64, 64) else {
        return;
    };
    let config = RenderConfig::default();
    let mut state =
        RenderState::from_context(context, config, &TextureSettings::default()).expect("state");
    let mut world = World::new();
    world.spawn(Skybox::from_picture("late.hdr"));
    let update = |state: &mut RenderState, world: &mut World| {
        let scene = extract_scene_data(world, (1, 1));
        let (device, queue) = (&state.context.device, &state.context.queue);
        state
            .sky
            .update((device, queue), &scene, Stores::of(world), None);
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

#[test]
fn req_core_028_a_returning_mesh_is_still_and_available_to_indirect_light() {
    use vibe_core::Parent;
    use vibe_renderer::{ProbeVolume, ReflectionProbe};

    let Some(mut state) = state() else { return };
    let mut world = World::new();
    let parent = world.spawn(Transform::default());
    let mesh = world.spawn((
        Parent(parent),
        Transform::default(),
        Mesh::cube(),
        Material::default(),
        ProbeVolume::default(),
        ReflectionProbe::default(),
    ));
    assert!(update(&mut state, &mut world) > 0);
    world.get_mut::<Transform>(mesh).expect("mesh").position = Vec3::X;
    update(&mut state, &mut world);
    let mut volumes = std::sync::Arc::from([]);
    for on in [false, false, true] {
        world.set_active(parent, on);
        world.apply_activation();
        world.get_mut::<Transform>(parent).expect("rig").position = Vec3::Y;
        world.get_mut::<Transform>(mesh).expect("mesh").position = Vec3::Z;
        update(&mut state, &mut world);
        let data = extract_scene_data(&mut world, (64, 64));
        state.probe_volumes(&data, &mut volumes);
        let mut passes = vibe_renderer::pass::PassResources::default();
        state.prepare_reflections(&data, &mut passes);
        let probes = passes.reflection_probes;
        assert_eq!(volumes.len(), usize::from(on));
        assert_eq!(probes.places.len(), usize::from(on));
        let table = state.objects.read().expect("objects");
        assert_eq!(table.objects().is_empty(), !on);
        assert!(table.objects().iter().all(|object| !object.moving));
        let transforms: Vec<_> = table.trace_objects().map(|(_, place)| place).collect();
        if on {
            assert_eq!(transforms, [Mat4::from_translation(Vec3::Y + Vec3::Z)]);
        } else {
            assert!(transforms.is_empty());
        }
    }
}

// REQ-RND-172, criterion 3
#[test]
fn req_rnd_172_bounced_light_meets_the_tinted_colour() {
    let Some(mut state) = state() else { return };
    let mut world = World::new();
    let grey = Material {
        base_color: glam::Vec4::new(0.5, 0.5, 0.5, 1.0),
        ..Default::default()
    };
    let cube = world.spawn((Transform::default(), Mesh::cube(), grey));
    let mut albedo = |world: &mut World| {
        update(&mut state, world);
        let table = state.objects.read().expect("the table of objects");
        let colours: Vec<_> = table
            .trace_objects()
            .map(|(object, _)| object.albedo)
            .collect();
        colours
    };
    assert_eq!(albedo(&mut world), [Vec3::splat(0.5)]);
    world.insert(cube, vibe_renderer::Tint::new(Vec3::new(1.0, 0.5, 0.25)));
    assert_eq!(albedo(&mut world), [Vec3::new(0.5, 0.25, 0.125)]);
}
