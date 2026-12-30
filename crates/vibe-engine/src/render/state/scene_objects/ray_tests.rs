//! The exact rays use the same material rows, asset versions and movers as raster drawing.

use std::io::Cursor;

use glam::Vec3;
use vibe_assets::{AssetNames, Assets, EncodedImage};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::rays::{Hit, Query, RasterRaySnapshot, Ray, RayError, RayPreference};
use vibe_renderer::work::CountedDevice;
use vibe_renderer::{
    LevelWater, Material, Mesh, RenderConfig, RenderContext, RenderError, WaterDepth,
};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::extraction::extract_scene_data;
use crate::render::{test_gpu, TextureSettings};

fn state() -> Option<RenderState> {
    test_gpu::keep_driver_loaded();
    let require_hardware = std::env::var_os("VIBE_REQUIRE_RAY_HARDWARE").is_some();
    let require_gpu = std::env::var_os("VIBE_REQUIRE_GPU").is_some() || require_hardware;
    let context = match pollster::block_on(RenderContext::new_headless_with_rays(
        64,
        64,
        Some(RayPreference::Hardware),
    )) {
        Ok(context) => context,
        Err(RenderError::Ray(RayError::UnsupportedHardware(reason))) if !require_hardware => {
            eprintln!("REQ-RND-027 raster ray scene not run: {reason}");
            return None;
        }
        Err(RenderError::Ray(RayError::NoAdapter(reason))) if !require_gpu => {
            eprintln!("REQ-RND-027 raster ray scene not run: {reason}");
            return None;
        }
        Err(error) => panic!("raster ray device: {error}"),
    };
    let config = RenderConfig {
        ray_shadows: Some(RayPreference::Hardware),
        ..Default::default()
    };
    let textures = TextureSettings {
        folder: None,
        ..Default::default()
    };
    let mut state = RenderState::from_context(context, config, &textures).expect("state");
    state.wait_for_copies();
    Some(state)
}

fn read(state: &RenderState, snapshot: &RasterRaySnapshot, rays: &[Ray]) -> Vec<Hit> {
    let (device, queue) = (&state.context.device, &state.context.queue);
    let mut encoder = device.create_command_encoder(&Default::default());
    let input = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Raster test rays"),
        contents: bytemuck::cast_slice(rays),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = (size_of::<Hit>() * rays.len()) as u64;
    let create = |usage| {
        device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Raster ray test results"),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let hits = create(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read = create(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    snapshot
        .prepare(device, &mut encoder, None)
        .expect("raster snapshot")
        .encode(
            device,
            &mut encoder,
            &input,
            &hits,
            rays.len() as u32,
            Query::Nearest,
        )
        .expect("query raster snapshot");
    encoder.copy_buffer_to_buffer(&hits, 0, &read, 0, size);
    let submission = queue.submit([encoder.finish()]).expect("frame submission");
    read_hits(device, &read, submission)
}

fn read_hits(
    device: &wgpu::Device,
    read: &wgpu::Buffer,
    submission: wgpu::SubmissionIndex,
) -> Vec<Hit> {
    let slice = read.slice(..);
    let (send, receive) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = send.send(result);
    });
    // No limit of time: a software driver whose cores are busy is slow, not wrong (#1334).
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: None,
        })
        .expect("frame complete");
    receive
        .try_recv()
        .expect("mapping complete")
        .expect("readable hits");
    let view = slice.get_mapped_range().expect("mapped ray hits");
    let hits = bytemuck::cast_slice::<u8, Hit>(&view).to_vec();
    drop(view);
    read.unmap();
    hits
}

fn frame(state: &mut RenderState, world: &mut World, rays: &[Ray]) -> Vec<Hit> {
    compute_global_transforms(world);
    let data = extract_scene_data(world, (64, 64));
    let mut resources = state.prepare_resources(&data, Stores::of(world), 1.0 / 60.0);
    // Initial asset admission is asynchronous in a running frame. Readback tests may wait
    // for the pending cache submission, then capture the next snapshot.
    if state.rays.pending() {
        state
            .context
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("mesh build completed");
        resources = state.prepare_resources(&data, Stores::of(world), 1.0 / 60.0);
    }
    assert!(!state.rays.pending());
    read(
        state,
        resources
            .ray_snapshot
            .as_ref()
            .expect("same raster frame has ray snapshot"),
        rays,
    )
}

fn transparent_picture() -> EncodedImage {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 0]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("alpha picture");
    EncodedImage::new(bytes).expect("picture")
}

#[test]
fn req_rnd_027_raster_scene_moves_and_publishes_actual_asset_coverage() {
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    let mover = world.spawn((
        Transform::from_xyz(0., 0., 2.),
        Mesh::cube(),
        Material::default(),
    ));
    let mut cutout = Material::default().with_alpha_cutoff(0.5);
    cutout.base_color_texture = Some("late-alpha.png".into());
    world.spawn((Transform::from_xyz(4., 0., 2.), Mesh::cube(), cutout));
    let mut blend = Material::default();
    blend.base_color.w = 0.3;
    world.spawn((Transform::from_xyz(8., 0., 2.), Mesh::cube(), blend));
    let rays = [0.12, 2.12, 4.12, 8.12].map(|x| Ray::new(Vec3::new(x, 0.13, 0.), Vec3::Z, 0., 5.));
    let found = |hits: Vec<Hit>| hits.into_iter().map(|hit| hit.found()).collect::<Vec<_>>();
    // While the raster draws the white fallback, the cut-out casts an opaque shadow.
    assert_eq!(
        found(frame(&mut state, &mut world, &rays)),
        [true, false, true, false]
    );
    world
        .get_mut::<Transform>(mover)
        .expect("the mover")
        .position
        .x = 2.;
    assert_eq!(
        found(frame(&mut state, &mut world, &rays)),
        [false, true, true, false]
    );
    let id = world
        .resource::<AssetNames>()
        .find::<EncodedImage>("late-alpha.png")
        .expect("texture name")
        .id();
    let mut images = Assets::<EncodedImage>::default();
    images.insert_with_id(id, transparent_picture());
    world.insert_resource(images);
    // The raster material's uploaded colour view is packed in the same topology transaction.
    assert_eq!(
        found(frame(&mut state, &mut world, &rays)),
        [false, true, false, false]
    );
}

#[test]
fn req_rnd_027_emissive_changes_keep_ray_topology() {
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    let cube = world.spawn((
        Transform::from_xyz(0., 0., 2.),
        Mesh::cube(),
        Material::default(),
    ));
    let rays = [Ray::new(Vec3::new(0.12, 0.13, 0.), Vec3::Z, 0., 5.)];
    assert!(frame(&mut state, &mut world, &rays)[0].found());
    let snapshot = |state: &RenderState| {
        state
            .rays
            .snapshot(&state.objects.read().expect("object table"))
            .expect("ray topology")
    };
    let before = snapshot(&state);
    let initial_stats = state.rays.stats();
    for i in 1..=4 {
        world
            .get_mut::<Material>(cube)
            .expect("emissive material")
            .emissive_intensity = i as f32 + 1.0;
        assert!(frame(&mut state, &mut world, &rays)[0].found());
        assert!(
            snapshot(&state).same_geometry(&before),
            "emissive change rebuilt the ray scene"
        );
    }
    let mut material = world.get_mut::<Material>(cube).expect("cut-out material");
    material.alpha_cutoff = Some(0.5);
    material.base_color.w = 0.0;
    drop(material);
    assert!(!frame(&mut state, &mut world, &rays)[0].found());
    assert!(!snapshot(&state).same_geometry(&before));
    let stats = state.rays.stats();
    assert_eq!(stats.blas_builds, initial_stats.blas_builds);
    assert_eq!(stats.geometry_copy_bytes, initial_stats.geometry_copy_bytes);
}

fn pending_raster(
    state: &mut RenderState,
    world: &mut World,
    entity: vibe_core::ecs::Entity,
    removed: Option<vibe_core::ecs::Entity>,
    rays: &[Ray],
) {
    compute_global_transforms(world);
    let data = extract_scene_data(world, (64, 64));
    state.bring_objects_up_to_date(&data, Stores::of(world));
    let snapshot = {
        let table = state.objects.read().expect("raster table");
        assert!(table.objects().iter().any(|object| object.entity == entity));
        assert!(!table
            .objects()
            .iter()
            .any(|object| Some(object.entity) == removed));
        state.rays.snapshot(&table).expect("pending ray scene")
    };
    assert!(!read(state, &snapshot, rays)[0].found());
}

#[test]
fn req_rnd_027_new_raster_piece_is_visible_before_ray_admission() {
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    let entity = world.spawn((
        Transform::from_xyz(0., 0., 2.),
        Mesh::cube(),
        Material::default(),
    ));
    let rays = [Ray::new(Vec3::new(0.12, 0.13, 0.), Vec3::Z, 0., 5.)];
    pending_raster(&mut state, &mut world, entity, None, &rays);
    assert!(frame(&mut state, &mut world, &rays)[0].found());
    // Replace the blocker in one raster frame: the old piece leaves, the new piece is
    // visible immediately, and neither casts a stale ray shadow while the BLAS builds.
    assert!(world.despawn(entity));
    let successor = world.spawn((
        Transform::from_xyz(0., 0., 2.),
        Mesh::primitive(vibe_renderer::PrimitiveType::Sphere { subdivisions: 8 }),
        Material::default(),
    ));
    pending_raster(&mut state, &mut world, successor, Some(entity), &rays);
    assert!(frame(&mut state, &mut world, &rays)[0].found());
}

#[test]
fn req_rnd_027_reloaded_model_under_same_handle_gets_new_ray_mesh() {
    use crate::asset_loading::{load, Named};
    use crate::asset_reload::{put_reread, reread, rereading};
    use vibe_assets::{AssetRoot, Model};
    let Some(mut state) = state() else {
        return;
    };
    struct TestFolder(std::path::PathBuf);
    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let folder =
        TestFolder(std::env::temp_dir().join(format!("vibe-ray-reload-{}", uuid::Uuid::new_v4())));
    std::fs::create_dir_all(&folder.0).expect("test folder");
    let file = "shape.gltf";
    let path = folder.0.join(file);
    std::fs::write(&path, super::reload_tests::square(1.0, 0.0)).expect("original model");
    let mut world = World::new();
    world.insert_resource(AssetRoot::new(&folder.0));
    let mut names = AssetNames::default();
    let id = names.handle::<Model>(file).id();
    world.insert_resource(names);
    load(&mut world, &[Named::Model(id)]);
    world.spawn((
        Transform::from_xyz(0., 0., 2.),
        Mesh::asset(file),
        Material::default(),
    ));
    let rays = [0.12, 4.12].map(|x| Ray::new(Vec3::new(x, 0.13, 0.0), Vec3::Z, 0., 5.));
    let found = |hits: Vec<Hit>| hits.into_iter().map(|hit| hit.found()).collect::<Vec<_>>();
    assert_eq!(found(frame(&mut state, &mut world, &rays)), [true, false]);
    let before = state.rays.stats();
    std::fs::write(&path, super::reload_tests::square(1.0, 4.0)).expect("updated model");
    let work = rereading(&world, file).expect("reload same model");
    assert_eq!(put_reread(&mut world, reread(work)).len(), 1);
    assert_eq!(
        world
            .resource::<AssetNames>()
            .find::<Model>(file)
            .expect("same handle")
            .id(),
        id
    );
    assert_eq!(found(frame(&mut state, &mut world, &rays)), [false, true]);
    let after = state.rays.stats();
    assert_eq!(after.blas_builds, before.blas_builds + 1);
    assert_eq!(after.meshes, before.meshes);
}

// REQ-ASSET-030, criteria 2 and 3: the scene for rays follows a model that a game changes in
// its store, and gives up the mesh of a model that a game takes out.
#[test]
fn req_asset_030_rays_hit_what_the_store_of_models_holds() {
    use vibe_assets::{AssetReader, GltfLoader, Handle, Model};
    let Some(mut state) = state() else {
        return;
    };
    let square = |x| {
        let bytes = super::reload_tests::square(1.0, x);
        let reader = AssetReader::new(move |_: &std::path::Path| Ok(bytes.clone()));
        GltfLoader::load_with(&reader, "shape.gltf").expect("a model")
    };
    let mut world = World::new();
    let mut names = AssetNames::default();
    let id = names.handle::<Model>("shape.gltf").id();
    world.insert_resource(names);
    let mut store = Assets::<Model>::default();
    store.insert_with_id(id, square(0.0));
    world.insert_resource(store);
    world.spawn((
        Transform::from_xyz(0., 0., 2.),
        Mesh::asset("shape.gltf"),
        Material::default(),
    ));
    let rays = [0.12, 4.12].map(|x| Ray::new(Vec3::new(x, 0.13, 0.0), Vec3::Z, 0., 5.));
    let found = |hits: Vec<Hit>| hits.into_iter().map(|hit| hit.found()).collect::<Vec<_>>();
    let mut seen = |world: &mut World| found(frame(&mut state, world, &rays));
    fn models(world: &mut World) -> &mut Assets<Model> {
        world.resource_mut::<Assets<Model>>().into_inner()
    }
    assert_eq!(seen(&mut world), [true, false]);

    // Another model under the handle, then a change in place.
    models(&mut world).insert_with_id(id, square(4.0));
    assert_eq!(seen(&mut world), [false, true]);
    *models(&mut world).get_mut(&Handle::new(id)).expect("it") = square(0.0);
    assert_eq!(seen(&mut world), [true, false]);

    // Taken out, put back, and the store cleared.
    assert!(models(&mut world).remove(&Handle::new(id)).is_some());
    assert_eq!(seen(&mut world), [false, false]);
    models(&mut world).insert_with_id(id, square(4.0));
    assert_eq!(seen(&mut world), [false, true]);
    models(&mut world).clear();
    assert_eq!(seen(&mut world), [false, false]);
}

// REQ-RND-157, criterion 1
#[test]
fn req_rnd_157_what_casts_no_shadow_is_not_among_the_rays_of_a_lamp() {
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    let cube = |x: f32, mesh: Mesh| (Transform::from_xyz(x, 0., 2.), mesh, Material::default());
    world.spawn(cube(0., Mesh::cube()));
    let free = world.spawn(cube(4., Mesh::cube().without_shadow()));
    // What only casts a shadow is among them, as what is seen and casts.
    world.spawn(cube(8., Mesh::cube().shadow_only()));
    let rays = [0.12, 4.12, 8.12].map(|x| Ray::new(Vec3::new(x, 0.13, 0.), Vec3::Z, 0., 5.));
    let found = |hits: Vec<Hit>| hits.into_iter().map(|hit| hit.found()).collect::<Vec<_>>();
    assert_eq!(
        found(frame(&mut state, &mut world, &rays)),
        [true, false, true]
    );
    // Told to cast again, it is found.
    world.insert(free, Mesh::cube());
    assert_eq!(found(frame(&mut state, &mut world, &rays)), [true; 3]);
}

#[test]
fn req_rnd_163_the_rays_of_a_lamp_go_through_water_with_a_depth() {
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    let place = Transform::from_scale(Vec3::new(8., 1., 8.));
    let sheet = (place, Mesh::plane(), Material::default());
    let water = world.spawn(sheet);
    world.insert(water, (LevelWater { ripples: 0. },));
    let down = [Ray::new(Vec3::new(0.12, 2., 0.13), Vec3::NEG_Y, 0., 5.)];
    assert!(frame(&mut state, &mut world, &down)[0].found());
    world.insert(water, (WaterDepth::default(),));
    assert!(!frame(&mut state, &mut world, &down)[0].found());
}

/// One mesh of two level grids of 65 x 65 cells, the left one at 0 and the right one at 0.5: more
/// triangles than one piece of a mesh has.
fn two_heights() -> Vec<u8> {
    const CELLS: u16 = 65;
    let (mut places, mut indices) = (Vec::new(), Vec::new());
    for (left, height) in [(-4.0, 0.0), (0.15, 0.5)] {
        let first = places.len() as u16;
        let part = |cell: u16| f32::from(cell) / f32::from(CELLS);
        for place in 0..(CELLS + 1) * (CELLS + 1) {
            let (column, row) = (place % (CELLS + 1), place / (CELLS + 1));
            places.push([left + 3.85 * part(column), height, 4.0 * part(row) - 2.0]);
        }
        for cell in 0..CELLS * CELLS {
            let corner = first + cell / CELLS * (CELLS + 1) + cell % CELLS;
            let below = corner + CELLS + 1;
            indices.extend([corner, below, corner + 1, corner + 1, below, below + 1]);
        }
    }
    super::reload_tests::model_file(&places, &indices)
}

// The upper grid is no water, so it still stops the light of a lamp and bounces that of the scene.
#[test]
fn req_rnd_163_rays_meet_what_is_no_water_in_a_mesh_with_water() {
    use vibe_assets::{AssetReader, GltfLoader, Model};
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    let mut names = AssetNames::default();
    let id = names.handle::<Model>("two.gltf").id();
    world.insert_resource(names);
    let reader = AssetReader::new(|_: &std::path::Path| Ok(two_heights()));
    let mut store = Assets::<Model>::default();
    let model = GltfLoader::load_with(&reader, "two.gltf").expect("a model");
    store.insert_with_id(id, model);
    world.insert_resource(store);
    let mesh = Mesh::asset("two.gltf");
    let water = world.spawn((Transform::default(), mesh, Material::default()));
    let down = [-2.0, 2.0].map(|x| Ray::new(Vec3::new(x, 2., 0.13), Vec3::NEG_Y, 0., 5.));
    let mut seen = |world: &mut World| {
        let hits = frame(&mut state, world, &down);
        let table = state.objects.read().expect("the table");
        // The cube beside it has twelve triangles, with places of its own.
        let grids = table
            .trace_objects()
            .filter(|(part, _)| part.mesh.triangles().len() > 12);
        let bounced = grids.flat_map(|(part, _)| part.mesh.triangles());
        let heights = bounced.flatten().map(|corner| corner.y);
        let lowest = heights.fold(f32::MAX, f32::min);
        let found = [hits[0].found(), hits[1].found()];
        (found, lowest, state.rays.stats().blas_builds)
    };
    let (found, lowest, builds) = seen(&mut world);
    assert_eq!((found, lowest), ([true, true], 0.0));
    let water_with_a_bed = || (LevelWater { ripples: 0. }, WaterDepth::default());
    world.insert(water, water_with_a_bed());
    let with_water = seen(&mut world);
    assert_eq!(with_water, ([false, true], 0.5, builds + 1));
    // A table that is made again knows the rest of the mesh.
    world.spawn((
        Transform::from_xyz(20., 9., 0.),
        Mesh::cube(),
        Material::default(),
    ));
    assert_eq!(seen(&mut world), ([false, true], 0.5, builds + 2));
}
