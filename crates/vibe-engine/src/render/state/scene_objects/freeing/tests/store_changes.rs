//! The renderer shows what the stores hold when a game changes a store itself
//! (REQ-ASSET-030): it takes an asset out, or puts other data under a handle.

use std::sync::{Arc, Weak};
use std::time::Instant;

use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::{AssetId, Handle};
use vibe_renderer::objects::DrawObject;
use vibe_renderer::Skybox;

use super::*;
use crate::render::textures::TextureId;

/// A model of this many triangles, side by side.
fn triangles(count: u32) -> Model {
    let mut model = triangle();
    let part = &mut model.meshes[0].parts[0];
    let corners = |at: f32| [[at, 0.0, 0.0], [at + 1.0, 0.0, 0.0], [at, 1.0, 0.0]];
    part.positions = (0..count).flat_map(|at| corners(at as f32)).collect();
    part.indices = Some((0..count * 3).collect());
    model
}

/// A picture of this many pixels in each direction.
fn picture_of(size: u32) -> EncodedImage {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(size, size, image::Rgba([30, 200, 30, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    EncodedImage::new(bytes).expect("a picture")
}

/// How many indices the table draws for an entity.
fn indices(state: &RenderState, entity: Entity) -> u32 {
    let table = state.objects.read().expect("the table");
    let of_entity = table.objects().iter().filter(|o| o.entity == entity);
    of_entity.map(|object| object.indices.len() as u32).sum()
}

/// The vertex buffers that the table draws an entity with.
fn buffers(state: &RenderState, entity: Entity) -> Vec<Arc<wgpu::Buffer>> {
    let table = state.objects.read().expect("the table");
    let of_entity = table.objects().iter().filter(|o| o.entity == entity);
    of_entity.map(|o| Arc::clone(&o.vertex_buffer)).collect()
}

/// The buffers of an entity, without keeping them.
fn weak_buffers(state: &RenderState, entity: Entity) -> Vec<Weak<wgpu::Buffer>> {
    buffers(state, entity).iter().map(Arc::downgrade).collect()
}

/// The size of the colour texture that the renderer has of the picture.
fn texture_size(state: &RenderState, world: &World) -> Option<[u32; 2]> {
    let [_, image] = named(world);
    let id = TextureId::File(image.id());
    state.textures.size(id, TextureContent::Color)
}

fn models(world: &mut World) -> &mut Assets<Model> {
    world.resource_mut::<Assets<Model>>().into_inner()
}

fn images(world: &mut World) -> &mut Assets<EncodedImage> {
    world.resource_mut::<Assets<EncodedImage>>().into_inner()
}

/// How a game puts other data under a handle.
#[derive(Clone, Copy, Debug)]
enum Way {
    RemoveThenInsert,
    InsertOver,
    ChangeInPlace,
    /// New stores take the place of the two stores, with other data under the same handles.
    NewStores,
}

const WAYS: [Way; 4] = [
    Way::RemoveThenInsert,
    Way::InsertOver,
    Way::ChangeInPlace,
    Way::NewStores,
];

/// The game puts a model of `count` triangles and a picture of 8 pixels under the two
/// handles, between two frames.
fn replace(world: &mut World, way: Way, count: u32) {
    let [model, image] = named(world).map(|named| named.id());
    let (new_model, new_picture) = (triangles(count), picture_of(8));
    match way {
        Way::RemoveThenInsert => {
            models(world).remove(&Handle::new(model));
            models(world).insert_with_id(model, new_model);
            images(world).remove(&Handle::new(image));
            images(world).insert_with_id(image, new_picture);
        }
        Way::InsertOver => {
            models(world).insert_with_id(model, new_model);
            images(world).insert_with_id(image, new_picture);
        }
        Way::ChangeInPlace => {
            *models(world).get_mut(&Handle::new(model)).expect("it") = new_model;
            *images(world).get_mut(&Handle::new(image)).expect("it") = new_picture;
        }
        Way::NewStores => {
            let (mut new_models, mut new_images) = (Assets::default(), Assets::default());
            new_models.insert_with_id(model, new_model);
            new_images.insert_with_id(image, new_picture);
            world.insert_resource(new_models);
            world.insert_resource(new_images);
        }
    }
}

/// A state that has drawn the model of one triangle and the cube with the picture of 4
/// pixels, and waits for its copies in every frame.
fn shown() -> Option<(RenderState, World, [Entity; 2])> {
    let mut state = state()?;
    state.wait_for_copies();
    let mut world = World::new();
    let entities = spawn(&mut world);
    update(&mut state, &mut world);
    load(&mut world);
    update(&mut state, &mut world);
    assert_eq!(indices(&state, entities[0]), 3);
    assert_eq!(texture_size(&state, &world), Some([4, 4]));
    Some((state, world, entities))
}

// REQ-ASSET-030, criterion 2
#[test]
fn req_asset_030_the_copies_of_an_asset_that_a_game_removes_are_freed() {
    let Some((mut state, mut world, [model, cube])) = shown() else {
        return;
    };
    let (models_kept, textures, bytes, bind_groups) = copies(&state);
    assert_eq!((models_kept, textures, bind_groups), (1, 1, 1));
    assert!(bytes > 0);
    let old = weak_buffers(&state, model);
    let with_picture = buffers(&state, cube).len();

    // The game takes both out of their stores itself. The entities still name them.
    let [of_model, of_image] = named(&world).map(|named| named.id());
    assert!(models(&mut world).remove(&Handle::new(of_model)).is_some());
    assert!(images(&mut world).remove(&Handle::new(of_image)).is_some());
    update(&mut state, &mut world);
    assert_eq!(copies(&state), (0, 0, 0, 0));
    assert_eq!(indices(&state, model), 0, "nothing of the model is drawn");
    assert_eq!(buffers(&state, cube).len(), with_picture, "the cube is");
    let released = old.iter().all(|buffer| buffer.upgrade().is_none());
    assert!(released, "something still holds the mesh of the model");

    // Loaded again under the same handles: the copies are made again.
    load(&mut world);
    update(&mut state, &mut world);
    assert_eq!(copies(&state), (1, 1, bytes, 1));
    assert_eq!(indices(&state, model), 3);
}

// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_other_data_under_a_handle_is_shown_in_the_next_frame() {
    for way in WAYS {
        let Some((mut state, mut world, [model, cube])) = shown() else {
            return;
        };
        let old = weak_buffers(&state, model);
        let old_material = buffers(&state, cube).len();
        replace(&mut world, way, 2);
        update(&mut state, &mut world);
        assert_eq!(indices(&state, model), 6, "{way:?}: the new mesh");
        assert_eq!(texture_size(&state, &world), Some([8, 8]), "{way:?}");
        let (models_kept, textures, _, bind_groups) = copies(&state);
        assert_eq!((models_kept, textures, bind_groups), (1, 1, 1), "{way:?}");
        assert_eq!(buffers(&state, cube).len(), old_material, "{way:?}");
        let released = old.iter().all(|buffer| buffer.upgrade().is_none());
        assert!(released, "{way:?}: something still holds the old mesh");
        // The place of the model counts as changed for whatever keeps a picture of it, as
        // the kept shadow maps do.
        let table = state.objects.read().expect("the table");
        assert!(!table.changes().is_empty(), "{way:?}");
    }
}

// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_a_copy_that_is_being_made_from_the_data_of_before_is_followed_by_the_new() {
    let Some(mut state) = state() else {
        return;
    };
    state.take_copies_within(Duration::ZERO);
    let mut world = World::new();
    let [model, _] = spawn(&mut world);
    update(&mut state, &mut world);
    load(&mut world);
    update(&mut state, &mut world);
    assert_eq!(state.pending_copies(), 2, "threads make the two copies");

    // The handles have data all the time, so the copies of the first data may be shown
    // until those of the second are there. They are never shown after them.
    replace(&mut world, Way::InsertOver, 2);
    let mut newest = (0, None);
    for _ in 0..5000 {
        update(&mut state, &mut world);
        let now = (indices(&state, model), texture_size(&state, &world));
        assert!(
            now.0 >= newest.0 && now.1 >= newest.1,
            "{now:?} after {newest:?}"
        );
        newest = now;
        if newest == (6, Some([8, 8])) && state.pending_copies() == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(newest, (6, Some([8, 8])));
    assert!(state.copies.old_models.is_empty() && state.copies.old_textures.is_empty());
}

// REQ-ASSET-030, criterion 7
#[test]
fn req_asset_030_a_model_that_changes_in_every_frame_costs_its_own_copy_only() {
    const OTHER: &str = "other.gltf";
    let Some((mut state, mut world, [model, cube])) = shown() else {
        return;
    };
    let other = world.spawn((Transform::default(), Mesh::asset(OTHER)));
    update(&mut state, &mut world);
    let names = world.resource::<AssetNames>();
    let of_other = names.find::<Model>(OTHER).expect("a handle").id();
    let [of_model, _] = named(&world).map(|named| named.id());
    models(&mut world).insert_with_id(of_other, triangles(1));
    update(&mut state, &mut world);
    let (kept_other, kept_cube) = (buffers(&state, other), buffers(&state, cube));
    let kept_copies = copies(&state);
    assert_eq!((kept_copies.0, kept_copies.1), (2, 1));

    for frame in 2..22 {
        let before = weak_buffers(&state, model);
        let shaped = models(&mut world).get_mut(&Handle::new(of_model));
        *shaped.expect("the model") = triangles(frame);
        update(&mut state, &mut world);
        assert_eq!(indices(&state, model), 3 * frame, "frame {frame}");
        let released = before.iter().all(|buffer| buffer.upgrade().is_none());
        assert!(
            released,
            "frame {frame}: the copy of the frame before stays"
        );
        // Nothing else is made again.
        assert_eq!(copies(&state), kept_copies, "frame {frame}");
        let same = |now: Vec<Arc<wgpu::Buffer>>, kept: &[Arc<wgpu::Buffer>]| {
            now.len() == kept.len() && now.iter().zip(kept).all(|(a, b)| Arc::ptr_eq(a, b))
        };
        assert!(same(buffers(&state, other), &kept_other), "frame {frame}");
        assert!(same(buffers(&state, cube), &kept_cube), "frame {frame}");
    }
}

// REQ-ASSET-030, criterion 7
#[test]
fn req_asset_030_many_removals_in_a_frame_free_their_copies_and_no_other() {
    const MADE: usize = 10_000;
    const SHOWN: usize = 100;
    let Some((mut state, mut world, [model, cube])) = shown() else {
        return;
    };
    // The game makes models itself. Entities show some of them.
    let name = |index: usize| format!("made/{index}.gltf");
    let entities: Vec<Entity> = (0..SHOWN)
        .map(|index| world.spawn((Transform::default(), Mesh::asset(name(index)))))
        .collect();
    update(&mut state, &mut world);
    let names = world.resource::<AssetNames>();
    let find = |index| names.find::<Model>(&name(index)).expect("a handle").id();
    let mut made: Vec<AssetId> = (0..SHOWN).map(find).collect();
    for id in &made {
        models(&mut world).insert_with_id(*id, triangles(1));
    }
    let more = (SHOWN..MADE).map(|_| models(&mut world).add(triangles(1)).id());
    made.extend(more.collect::<Vec<_>>());
    update(&mut state, &mut world);
    let (kept_model, kept_cube) = (buffers(&state, model), buffers(&state, cube));
    let (_, textures, bytes, bind_groups) = copies(&state);
    assert_eq!(state.models.len(), SHOWN + 1);

    // All of them go in one frame.
    for id in &made {
        models(&mut world).remove(&Handle::new(*id));
    }
    let start = Instant::now();
    state.free_copies(Stores::of(&world));
    let looking = start.elapsed();
    update(&mut state, &mut world);
    eprintln!("{MADE} removals, {SHOWN} of them with a copy: the renderer looked for {looking:?}");
    assert_eq!(copies(&state), (1, textures, bytes, bind_groups));
    assert!(entities.iter().all(|entity| indices(&state, *entity) == 0));
    let same = |now: Vec<Arc<wgpu::Buffer>>, kept: &[Arc<wgpu::Buffer>]| {
        now.len() == kept.len() && now.iter().zip(kept).all(|(a, b)| Arc::ptr_eq(a, b))
    };
    assert!(same(buffers(&state, model), &kept_model));
    assert!(same(buffers(&state, cube), &kept_cube));
}

// REQ-ASSET-030, criterion 3
#[test]
fn req_asset_030_the_sky_shows_the_picture_that_its_store_holds() {
    const SKY: &str = "day.hdr";
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    world.spawn(Skybox::from_picture(SKY));
    let update = |state: &mut RenderState, world: &mut World| {
        let scene = extract_scene_data(world, (1, 1));
        let (device, queue) = (&state.context.device, &state.context.queue);
        state
            .sky
            .update((device, queue), &scene, Stores::of(world), None);
        state.sky.version
    };
    let built_in = update(&mut state, &mut world);
    let names = world.resource::<AssetNames>();
    let picture = names.find::<HdrImage>(SKY).expect("a handle");
    let sky = |value: f32| HdrImage::new(64, 32, vec![value; 64 * 32 * 3]);
    let mut skies = Assets::<HdrImage>::default();
    skies.insert_with_id(picture.id(), sky(1.0));
    world.insert_resource(skies);
    let first = update(&mut state, &mut world);
    assert_eq!(first, built_in + 1, "the picture is shown");
    assert_eq!(update(&mut state, &mut world), first);

    // Other data under the handle: the maps are drawn again, once, in the next frame.
    let skies = world.resource_mut::<Assets<HdrImage>>().into_inner();
    skies.insert_with_id(picture.id(), sky(2.0));
    let second = update(&mut state, &mut world);
    assert_eq!(second, first + 1, "the maps show the picture of before");
    assert_eq!(update(&mut state, &mut world), second);

    // Taken out of the store: the built-in sky, until the picture is there again.
    let skies = world.resource_mut::<Assets<HdrImage>>().into_inner();
    assert!(skies.remove(&picture).is_some());
    let without = update(&mut state, &mut world);
    assert_eq!(without, second + 1, "the maps show a picture that is gone");
    let skies = world.resource_mut::<Assets<HdrImage>>().into_inner();
    skies.insert_with_id(picture.id(), sky(3.0));
    assert_eq!(update(&mut state, &mut world), without + 1);
}

mod running;
