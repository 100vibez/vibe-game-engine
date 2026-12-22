//! The exact rays use the same material rows, asset versions and movers as raster drawing.

use std::io::Cursor;
use std::time::Duration;

use glam::Vec3;
use vibe_assets::{AssetNames, Assets, EncodedImage};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::rays::{Hit, Query, RasterRaySnapshot, Ray, RayError, RayPreference};
use vibe_renderer::work::CountedDevice;
use vibe_renderer::{Material, Mesh, RenderConfig, RenderContext, RenderError};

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
        .prepare(device, &mut encoder)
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
    let timeout = Duration::from_secs(10);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })
        .expect("frame complete");
    receive
        .recv_timeout(timeout)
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
    compute_global_transforms(&mut world);
    let data = extract_scene_data(&mut world, (64, 64));
    state.bring_objects_up_to_date(&data.entities, Stores::of(&world));
    let snapshot = {
        let table = state.objects.read().expect("raster table");
        assert!(table.objects().iter().any(|object| object.entity == entity));
        state.rays.snapshot(&table).expect("pending ray scene")
    };
    let rays = [Ray::new(Vec3::new(0.12, 0.13, 0.), Vec3::Z, 0., 5.)];
    assert!(!read(&state, &snapshot, &rays)[0].found());
    assert!(frame(&mut state, &mut world, &rays)[0].found());
}
