//! A file that changed is read again, and the renderer draws what it holds now (REQ-ASSET-029).

use std::io::Cursor;
use std::path::PathBuf;

use glam::Vec3;
use image::{ImageFormat, Rgba, RgbaImage};
use vibe_assets::{AssetNames, AssetRoot, Assets, Model};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Camera, Material, Mesh, RenderConfig, Smoothing, Sprite, Tonemapping};

use super::RenderState;
use crate::asset_loading::{load, Named, Stores};
use crate::asset_reload::{put_reread, reread, rereading};
use crate::render::capture::read_texture;
use crate::render::extraction::extract_scene_data;
use crate::render::{test_gpu, TextureSettings};

const SIZE: u32 = 32;
const PICTURE: &str = "colour.png";
const MODEL: &str = "shape.gltf";

/// A black world with a camera in which a unit is a pixel, its files in a folder of its own.
struct Stage {
    state: RenderState,
    target: wgpu::Texture,
    world: World,
    folder: PathBuf,
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Stage {
    fn new() -> Option<Self> {
        let context = test_gpu::headless(SIZE, SIZE)?;
        let mut config = RenderConfig {
            smoothing: Smoothing::None,
            tonemapping: Tonemapping::None,
            ..Default::default()
        };
        config.debug.uniform_sky = Some(0.0);
        let target = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Reload Test Output"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: context.surface_format(),
            usage: context.surface_config.usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let settings = TextureSettings {
            folder: None,
            ..Default::default()
        };
        let state = RenderState::from_context(context, config, &settings).expect("state");
        let folder = std::env::temp_dir().join(format!("vibe-reload-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let mut world = World::new();
        world.insert_resource(AssetRoot::new(&folder));
        world.insert_resource(AssetNames::default());
        let camera = Camera::orthographic(SIZE as f32, 0.1, 100.0);
        world.spawn((Transform::from_xyz(0.0, 0.0, 10.0), camera));
        Some(Self {
            state,
            target,
            world,
            folder,
        })
    }

    /// Draws a frame that waits for its copies, and returns the colour in the middle.
    fn draw(&mut self) -> [u8; 3] {
        let [r, g, b, _] = self.frame_that_waits().get_pixel(SIZE / 2, SIZE / 2).0;
        [r, g, b]
    }

    /// Draws a frame that waits for its copies, and returns its picture.
    fn frame_that_waits(&mut self) -> RgbaImage {
        self.state.wait_for_copies();
        self.frame()
    }

    /// Draws a frame, and returns its picture.
    fn frame(&mut self) -> RgbaImage {
        compute_global_transforms(&mut self.world);
        let scene = extract_scene_data(&mut self.world, (1, 1));
        let view = self.target.create_view(&Default::default());
        self.state
            .render_graph_frame(&view, &scene, Stores::of(&self.world), 1.0 / 60.0)
            .expect("the frame is drawn");
        self.state.next_frame();
        let context = &self.state.context;
        read_texture(&context.device, &context.queue, &self.target).expect("a picture")
    }

    fn write(&self, file: &str, bytes: &[u8]) {
        std::fs::write(self.folder.join(file), bytes).expect("written");
    }

    /// Loads the asset of `file` as loading does, from its file.
    fn load(&mut self, named: fn(vibe_assets::AssetId) -> Named, file: &str) {
        let id = self
            .world
            .resource_mut::<AssetNames>()
            .handle::<()>(file)
            .id();
        load(&mut self.world, &[named(id)]);
    }

    /// The editor says that `file` changed: it is read again.
    fn reread(&mut self, file: &str) -> Vec<String> {
        let work = rereading(&self.world, file).expect("the game has the asset");
        put_reread(&mut self.world, reread(work))
    }
}

fn png(colour: [u8; 3]) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let [r, g, b] = colour;
    RgbaImage::from_pixel(8, 8, Rgba([r, g, b, 255]))
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("a PNG in memory");
    bytes.into_inner()
}

/// How strongly the material glows, so that its colour is clearly seen.
const EMISSIVE: f32 = 1.0;

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

#[test]
fn req_asset_029_a_sprite_shows_the_picture_whose_file_changed() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.write(PICTURE, &png(RED));
    let sprite = Sprite::new(PICTURE).with_pixels_per_unit(0.25);
    stage.world.spawn((Transform::default(), sprite));
    stage.load(Named::Image, PICTURE);
    let [r, _, b] = stage.draw();
    assert!(r > 250 && b < 5, "red: {r}, blue: {b}");

    stage.write(PICTURE, &png(BLUE));
    let told = stage.reread(PICTURE);

    assert_eq!(told.len(), 1, "{told:?}");
    // The texture of a sprite is made on a thread: the sprite waits for it, frame by frame.
    let [r, _, b] = (0..10)
        .map(|_| stage.draw())
        .find(|colour| *colour != [0, 0, 0])
        .unwrap_or_default();
    assert!(
        b > 250 && r < 5,
        "the picture of the new file: red {r}, blue {b}"
    );
}

#[test]
fn req_asset_029_a_material_shows_the_picture_whose_file_changed() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.write(PICTURE, &png(RED));
    let material = Material {
        base_color: glam::Vec4::new(0.0, 0.0, 0.0, 1.0),
        emissive: Vec3::ONE,
        emissive_intensity: EMISSIVE,
        emissive_texture: Some(PICTURE.to_owned()),
        ..Default::default()
    };
    let place = Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(8.0));
    stage.world.spawn((place, Mesh::cube(), material));
    stage.load(Named::Image, PICTURE);
    let [r, _, b] = stage.draw();
    assert!(r > 50 && b < r / 4, "red: {r}, blue: {b}");

    stage.write(PICTURE, &png(BLUE));
    stage.reread(PICTURE);

    let [r, _, b] = stage.draw();
    assert!(b > 50 && r < b / 4, "now blue: red {r}, blue {b}");
}

/// A glTF file of one square of `size` metres around `x` along the width, facing the
/// camera, without a material.
pub(super) fn square(size: f32, x: f32) -> Vec<u8> {
    let h = size / 2.0;
    let (l, r) = (x - h, x + h);
    let positions: [[f32; 3]; 4] = [[l, -h, 0.0], [r, -h, 0.0], [r, h, 0.0], [l, h, 0.0]];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
    model_file(&positions, &indices)
}

/// A model of one mesh with these triangles.
pub(super) fn model_file(positions: &[[f32; 3]], indices: &[u16]) -> Vec<u8> {
    let mut buffer: Vec<u8> = positions
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let (places, all) = (buffer.len(), indices.len() * 2);
    buffer.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let data = base64_of(&buffer);
    let corners = || positions.iter().copied().map(Vec3::from);
    let min = corners().reduce(Vec3::min).expect("a corner").to_array();
    let max = corners().reduce(Vec3::max).expect("a corner").to_array();
    let json = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1 }] }],
        "buffers": [{ "byteLength": buffer.len(), "uri": format!("data:application/octet-stream;base64,{data}") }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": places },
            { "buffer": 0, "byteOffset": places, "byteLength": all }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": positions.len(), "type": "VEC3",
              "min": min, "max": max },
            { "bufferView": 1, "componentType": 5123, "count": indices.len(), "type": "SCALAR" }
        ]
    });
    serde_json::to_vec(&json).expect("the file")
}

/// The data in base 64, for a URI of data.
fn base64_of(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                text.push(DIGITS[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// The first corner of the first mesh of the model in the store.
fn corner(world: &World) -> [f32; 3] {
    let names = world.resource::<AssetNames>();
    let handle = names.find::<Model>(MODEL).expect("a handle");
    let scene = world
        .resource::<Assets<Model>>()
        .get(&handle)
        .expect("loaded");
    scene.meshes[0].parts[0].positions[0]
}

#[test]
fn req_asset_029_a_model_whose_file_changed_shows_its_new_mesh() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.write(MODEL, &square(4.0, 10.0));
    let material = Material {
        base_color: glam::Vec4::new(0.0, 0.0, 0.0, 1.0),
        emissive: Vec3::ONE,
        emissive_intensity: 1.0,
        ..Default::default()
    };
    stage
        .world
        .spawn((Transform::default(), Mesh::asset(MODEL), material));
    stage.load(Named::Model, MODEL);
    assert_eq!(corner(&stage.world), [8.0, -2.0, 0.0]);
    assert_eq!(
        stage.draw(),
        [0, 0, 0],
        "the small square is beside the middle"
    );

    stage.write(MODEL, &square(20.0, 0.0));
    stage.reread(MODEL);

    assert_eq!(
        corner(&stage.world),
        [-10.0, -10.0, 0.0],
        "the mesh of the new file"
    );
    let big = stage.draw();
    assert!(
        big.iter().all(|c| *c > 50),
        "the new square covers the middle: {big:?}"
    );
}

#[test]
fn req_rnd_092_kept_shadow_updates_when_cutout_arrives_and_reloads() {
    use vibe_renderer::work::LampMapRedraw;
    let Some(mut stage) = Stage::new() else {
        return;
    };
    add_cutout_and_receiver(&mut stage);
    let blocked = stage.draw();
    assert_eq!(blocked, stage.draw());
    assert_eq!(stage.state.frame_counts().lamp_maps, [0; 8]);
    let mut bytes = Cursor::new(Vec::new());
    RgbaImage::from_pixel(8, 8, Rgba([255, 255, 255, 0]))
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("transparent PNG");
    stage.write(PICTURE, &bytes.into_inner());
    stage.load(Named::Image, PICTURE);
    let lit = stage.draw();
    assert!(
        lit[0] > blocked[0].saturating_add(30),
        "arriving cutout: {blocked:?}, {lit:?}"
    );
    assert!(stage.state.frame_counts().lamp_maps[LampMapRedraw::Caster as usize] > 0);
    assert_eq!(lit, stage.draw());
    assert_eq!(stage.state.frame_counts().lamp_maps, [0; 8]);
    stage.write(PICTURE, &png([255; 3]));
    stage.reread(PICTURE);
    assert_eq!(
        blocked,
        stage.draw(),
        "opaque reload must restore the shadow immediately"
    );
    assert!(stage.state.frame_counts().lamp_maps[LampMapRedraw::Caster as usize] > 0);
}

fn add_cutout_and_receiver(stage: &mut Stage) {
    use vibe_renderer::{LampShadows, PointLight};
    let mut config = stage.state.pipeline_config.clone();
    config.lamp_shadows = LampShadows::SharedMaps { resolution: 512 };
    stage.state.update_pipeline_config(config);
    stage.state.rebuild_pipeline();
    stage.world.spawn((
        Transform::from_xyz(0.0, 0.0, -0.5).with_scale(Vec3::new(12.0, 12.0, 1.0)),
        Mesh::cube(),
        Material::default(),
    ));
    stage.world.spawn((
        Transform::from_xyz(4.0, 0.0, 4.0),
        PointLight::new(Vec3::ONE, 16.0)
            .with_intensity(80.0)
            .with_shadows(true),
    ));
    let cutout = Material {
        alpha_cutoff: Some(0.5),
        base_color_texture: Some(PICTURE.into()),
        ..Default::default()
    };
    stage.world.spawn((
        Transform::from_xyz(2.0, 0.0, 2.0).with_scale(Vec3::splat(1.7)),
        Mesh::cube(),
        cutout,
    ));
}

mod store_changes;
