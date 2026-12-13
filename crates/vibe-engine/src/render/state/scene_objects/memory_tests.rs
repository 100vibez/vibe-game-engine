//! A scene with textures that do not fit into the memory of the GPU (REQ-RND-026).

use std::io::Cursor;

use glam::{Vec3, Vec4};
use image::RgbaImage;
use vibe_assets::gpu_texture::{GpuTexture, TextureContent};
use vibe_assets::{AssetId, AssetNames, Assets, EncodedImage};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Camera, DirectionalLight, Material, Mesh, RenderConfig};

use crate::asset_loading::Stores;
use crate::render::capture::read_texture;
use crate::render::extraction::extract_scene_data;
use crate::render::state::RenderState;
use crate::render::test_gpu::{headless, keep_driver_loaded};
use crate::render::textures::{TextureId, Textures, MATERIAL_CONTENTS};
use crate::render::TextureSettings;

const SIZE: u32 = 64;
const SMALL: &str = "small.png";
const LARGE: [&str; 5] = ["color.png", "metal.png", "normal.png", "glow.png", "ao.png"];

/// A GPU with a limit for its memory that textures of the given size do not fit into.
///
/// The limit is a part of the memory that the driver offers, and `wgpu` gives the same error
/// as when all of it is used. The first limit that leaves room for a device is taken, and
/// the textures are as large as the GPU allows. `None` if there is no such limit: not every
/// backend has one.
///
/// The memory that the driver offers changes with the other programs: Mesa's software driver
/// counts all memory of the computer that is in use. A texture that did not fit a moment ago
/// can fit now.
fn full_gpu() -> Option<(wgpu::Device, wgpu::Queue, u32)> {
    keep_driver_loaded();
    let (device, queue, side) = (1..=100).find_map(|percent| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all().with_env(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds {
                for_resource_creation: Some(percent),
                for_device_loss: None,
            },
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(instance.request_adapter(&options)).ok()?;
        let side = adapter.limits().max_texture_dimension_2d;
        let description = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                max_texture_dimension_2d: side,
                ..Default::default()
            },
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&description)).ok()?;
        Some((device, queue, side))
    })?;
    MATERIAL_CONTENTS
        .iter()
        .all(|content| {
            let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            drop(device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::render::textures::format(*content, false),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }));
            pollster::block_on(memory.pop()).is_some()
        })
        .then_some((device, queue, side))
}

/// A texture of a kind with `side` × `side` pixels, all of them zero.
fn texture(content: TextureContent, side: u32) -> GpuTexture {
    let mut texture = GpuTexture {
        content,
        is_compressed: false,
        width: side,
        height: side,
        levels: Vec::new(),
        average_color: [1.0; 3],
    };
    // Memory that is zero is not taken from the computer before it is written.
    texture.levels.push(vec![0; texture.level_bytes(0)]);
    texture
}

fn state() -> Option<RenderState> {
    let context = headless(SIZE, SIZE)?;
    let settings = TextureSettings {
        folder: None,
        ..Default::default()
    };
    let state = RenderState::from_context(context, RenderConfig::default(), &settings);
    let mut state = state.expect("state");
    state.wait_for_copies();
    Some(state)
}

/// A world with a cube on the left that shows the small picture.
fn world() -> World {
    let mut world = World::new();
    let eye = Transform::from_position(Vec3::new(0.0, 0.0, 4.0));
    world.spawn((eye, Camera::default()));
    let light = DirectionalLight::new(Vec3::new(-0.2, -0.3, -1.0).normalize(), Vec3::ONE);
    world.spawn(light);
    let material = Material {
        base_color_texture: Some(SMALL.to_owned()),
        ..Default::default()
    };
    let left = Transform::from_position(Vec3::NEG_X);
    world.spawn((left, Mesh::cube(), material));
    world
}

/// The cube on the right, whose material shows the pictures of `textures`.
fn right_cube(textures: [Option<&str>; 5]) -> (Transform, Mesh, Material) {
    let [color, metal, normal, glow, occlusion] = textures.map(|name| name.map(str::to_owned));
    let material = Material {
        base_color: Vec4::new(0.05, 0.3, 0.05, 1.0),
        metallic: 0.2,
        roughness: 0.7,
        emissive: Vec3::new(0.0, 0.0, 0.1),
        base_color_texture: color,
        metallic_roughness_texture: metal,
        normal_texture: normal,
        emissive_texture: glow,
        ao_texture: occlusion,
        ..Default::default()
    };
    (Transform::from_position(Vec3::X), Mesh::cube(), material)
}

/// Puts a red picture into the store for every name that the world has a handle for.
fn load_pictures(world: &mut World, names: &[&str]) {
    let mut bytes = Vec::new();
    RgbaImage::from_pixel(4, 4, image::Rgba([200, 30, 30, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    let picture = EncodedImage::new(bytes).expect("a picture");
    extract_scene_data(world, 1.0);
    let mut images = Assets::<EncodedImage>::default();
    for name in names {
        let handles = world.resource::<AssetNames>();
        let handle = handles.find::<EncodedImage>(name).expect("a handle");
        images.insert_with_id(handle.id(), picture.clone());
    }
    world.insert_resource(images);
}

fn texture_id(world: &World, name: &str) -> TextureId {
    let handle = world.resource::<AssetNames>().find::<EncodedImage>(name);
    TextureId::File(handle.expect("a handle").id())
}

/// Draws a frame of the world.
fn draw(state: &mut RenderState, world: &mut World) -> RgbaImage {
    compute_global_transforms(world);
    let scene = extract_scene_data(world, 1.0);
    let target = state
        .context
        .device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Picture"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: state.context.surface_format(),
            usage: state.context.surface_config.usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    state
        .render_graph_frame(&view, &scene, Stores::of(world), 1.0 / 60.0)
        .expect("the frame is drawn");
    state.next_frame();
    read_texture(&state.context.device, &state.context.queue, &target).expect("a picture")
}

/// The largest difference of a channel between two pictures, in the columns of a range.
fn difference(a: &RgbaImage, b: &RgbaImage, columns: std::ops::Range<u32>) -> u8 {
    let pixels = a.enumerate_pixels().zip(b.pixels());
    pixels
        .filter(|((x, ..), _)| columns.contains(x))
        .flat_map(|((.., a), b)| a.0.into_iter().zip(b.0))
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .expect("the pictures have pixels")
}

// REQ-RND-026, criteria 1 and 3
//
// The memory of the GPU is full for the textures from the moment the small one is loaded, so
// that each large one is refused whatever the other programs on the computer use.
// `the_gpu_refuses_a_texture_with_the_error_that_the_engine_handles` shows that a real GPU
// refuses a texture with the same error.
#[test]
fn req_rnd_026_textures_that_do_not_fit_are_replaced_and_the_loaded_ones_stay() {
    let Some(mut state) = state() else {
        return;
    };
    let mut world = world();
    load_pictures(&mut world, &[SMALL]);
    let before = draw(&mut state, &mut world);
    assert_eq!(state.textures.count(), 1);

    // The cube on the right names a picture of each kind, and none of them fits.
    world.spawn(right_cube(LARGE.map(Some)));
    load_pictures(&mut world, &[&[SMALL], &LARGE[..]].concat());
    state.textures.fill_memory();
    for (name, content) in LARGE.into_iter().zip(MATERIAL_CONTENTS) {
        let id = texture_id(&world, name);
        let made = Ok(vec![texture(content, 512)]);
        let taken = state.textures.take((id, name), &[content], made);
        assert_eq!(taken, Ok(()));
        assert!(state.textures.view(id, content).is_none(), "{name} fits");
        assert!(state.textures.knows(id, content), "{name} is tried again");
    }
    let after = draw(&mut state, &mut world);

    // Criterion 3: the texture of the cube on the left is there, and the cube shows it.
    let small = texture_id(&world, SMALL);
    assert_eq!(state.textures.count(), 1);
    assert!(state.textures.view(small, MATERIAL_CONTENTS[0]).is_some());
    assert_eq!(difference(&before, &after, 0..SIZE / 2), 0);

    // Criterion 1: the cube on the right looks like one without any textures. The default
    // texture for metal and roughness says that nothing is metal, and halves the roughness.
    let mut plain = self::world();
    let (place, mesh, mut material) = right_cube([None; 5]);
    material.metallic = 0.0;
    material.roughness *= 128.0 / 255.0;
    plain.spawn((place, mesh, material));
    load_pictures(&mut plain, &[SMALL]);
    let expected = draw(&mut self::state().expect("there is a GPU"), &mut plain);
    assert!(difference(&before, &after, SIZE / 2..SIZE) > 50, "no cube");
    // A flat normal map is 128 of 255, a little more than the middle. The tilt of 0.3 degrees
    // changes the light by up to 4 steps.
    let wrong = difference(&expected, &after, 0..SIZE);
    assert!(
        wrong <= 6,
        "{wrong}: the cube does not show the default textures"
    );
}

// REQ-RND-026, criterion 1: what a GPU whose memory is full does with a texture
#[test]
fn the_gpu_refuses_a_texture_with_the_error_that_the_engine_handles() {
    let Some((device, queue, side)) = full_gpu() else {
        eprintln!("skipped: the memory of this GPU cannot be limited");
        return;
    };
    let settings = TextureSettings {
        folder: None,
        ..Default::default()
    };
    let mut textures = Textures::new(&device, &queue, &settings);
    let id = TextureId::File(AssetId::new(1));
    // The data is as large as the texture, so that nothing goes wrong if it fits after all.
    let large = texture(TextureContent::Color, side);
    let other_errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
    textures.add(id, "large.png", &large);
    assert!(pollster::block_on(other_errors.pop()).is_none());
    if textures.view(id, TextureContent::Color).is_some() {
        // Only the driver decides, and its memory changed since `full_gpu` looked at it.
        eprintln!("skipped: the GPU had memory for the texture after all");
        return;
    }
    assert!(
        textures.knows(id, TextureContent::Color),
        "it is tried again"
    );
    assert_eq!(textures.count(), 0);
}
