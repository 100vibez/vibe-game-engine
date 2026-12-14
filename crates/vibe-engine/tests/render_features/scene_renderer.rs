//! Drawing a scene into a texture of the caller, on the device of the caller (REQ-RND-036).

use std::path::Path;
use std::sync::mpsc;

use image::RgbaImage;
use vibe_engine::advanced::{RenderContext, Uuid};
use vibe_engine::assets::AssetRoot;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::{HeadlessRenderer, SceneRenderer, TextureSettings};
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::renderer::{
    Camera, Exposure, IndirectLight, PointLight, Projection, RenderConfig, Skybox, Smoothing,
};
use vibe_engine::scene::{EntityData, SceneBuilderExt, SceneDocument};

use crate::common::{cast_shadows, matte, require_gpu, split_texture, sun_light};
use crate::models;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub(crate) const SIZE: (u32, u32) = (256, 144);
const STEP: f32 = 1.0 / 60.0;
/// Enough frames for the temporal effects of the default configuration to have a past.
const FRAMES: u32 = 12;

/// A program with a device and a texture of its own, as the editor has.
pub(crate) struct Caller {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    picture: wgpu::Texture,
    pub renderer: SceneRenderer,
}

impl Caller {
    /// `None` when there is no GPU to test on.
    pub fn new(config: RenderConfig) -> Option<Self> {
        Self::with_root(config, AssetRoot::default())
    }

    /// The same, with the folder that the files of a scene are read from.
    pub fn with_root(config: RenderConfig, root: AssetRoot) -> Option<Self> {
        Self::with_format(config, root, FORMAT)
    }

    /// The same, for pictures of another format.
    pub fn with_format(
        config: RenderConfig,
        root: AssetRoot,
        format: wgpu::TextureFormat,
    ) -> Option<Self> {
        crate::gpu_driver::keep_driver_loaded();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all().with_env(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = match pollster::block_on(instance.request_adapter(&options)) {
            Ok(adapter) => adapter,
            Err(err) if std::env::var_os("VIBE_REQUIRE_GPU").is_none() => {
                eprintln!("skipped: {err}");
                return None;
            }
            Err(err) => panic!("no adapter: {err}"),
        };
        let (device, queue) =
            pollster::block_on(RenderContext::request_device(&adapter)).expect("a device");
        let gpu = (instance, adapter, device.clone(), queue.clone());
        let context = RenderContext::on_device(gpu, format, SIZE);
        let textures = TextureSettings::default();
        let renderer = SceneRenderer::new(context, config, &textures, root).expect("a renderer");
        Some(Self {
            picture: texture(&device, SIZE, format),
            device,
            queue,
            renderer,
        })
    }

    pub fn show(&mut self, scene: &SceneDocument) {
        let warnings = self.renderer.show(scene).expect("the scene is spawned");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    pub fn draw(&mut self, frames: u32) -> RgbaImage {
        let view = self.picture.create_view(&Default::default());
        for _ in 0..frames {
            self.renderer.draw(&view, STEP).expect("a picture");
        }
        read(&self.device, &self.queue, &self.picture)
    }
}

fn texture(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Picture of the caller"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn read(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> RgbaImage {
    let (width, height) = (texture.width(), texture.height());
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let (send, done) = mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy is done");
    done.recv().expect("an answer").expect("a mapped buffer");
    let data = buffer.slice(..).get_mapped_range().expect("mapped");
    let rows = data.chunks(row as usize);
    let pixels = rows
        .flat_map(|line| line[..(width * 4) as usize].to_vec())
        .collect();
    RgbaImage::from_raw(width, height, pixels).expect("the size fits")
}

/// Where the tests look from.
pub(crate) fn eye() -> (Vec3, Quat) {
    (Vec3::new(0.5, 1.5, 6.0), Quat::from_rotation_x(-0.15))
}

pub(crate) fn lens() -> Camera {
    Camera {
        projection: Projection::Perspective {
            fov: 0.9,
            aspect: 1.0,
            near: 0.2,
            far: 300.0,
        },
        ..Default::default()
    }
}

/// A scene with a floor, shapes, a model with a texture, two kinds of light and a child of
/// a parent that is moved, turned and scaled. It has no camera.
fn scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Caller");
    let floor = scene.spawn_plane().scale(20.0, 1.0, 20.0);
    floor.material(matte(0.5, 0.5, 0.5)).build();
    let parent = scene
        .spawn_cube()
        .position(-1.5, 0.5, 0.0)
        .rotation(Quat::from_rotation_y(0.7))
        .material(matte(0.8, 0.2, 0.2))
        .build();
    let child = scene.spawn_sphere().position(0.0, 1.0, 0.0);
    child.parent(parent).material(matte(0.2, 0.4, 0.8)).build();
    let mut content = models::textured();
    let picture = models::write_image("scene_renderer", [230, 20, 20, 255], [20, 20, 230, 255]);
    content["images"] = serde_json::json!([{ "uri": picture }]);
    let model = models::write_gltf("scene_renderer", content);
    scene
        .spawn("Model")
        .position(1.5, 1.0, 0.0)
        .mesh_asset(&model)
        .build();
    let sun = sun_light();
    scene
        .spawn("Sky")
        .component("Skybox", &Skybox::default())
        .build();
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    let lamp = PointLight::new(Vec3::new(1.0, 0.7, 0.4), 8.0).with_intensity(6.0);
    let place = scene.spawn("Lamp").position(1.0, 2.0, 2.0);
    place.component("PointLight", &lamp).build();
    scene
}

/// A configuration with the features that go on over several pictures, and with shadows.
fn with_past() -> RenderConfig {
    let mut config = RenderConfig {
        smoothing: Smoothing::Temporal,
        exposure: Exposure::Adapting(Default::default()),
        indirect_light: IndirectLight::Probes,
        ..Default::default()
    };
    cast_shadows(&mut config);
    config
}

pub(crate) fn named(scene: &SceneDocument, name: &str) -> Uuid {
    let entity = scene.entities.iter().find(|entity| entity.name == name);
    entity.expect("an entity of that name").id
}

/// The picture of a scene in a renderer that has shown no other.
fn fresh(scene: &SceneDocument) -> Option<RgbaImage> {
    let mut caller = Caller::new(RenderConfig::default())?;
    caller.show(scene);
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    Some(caller.draw(2))
}

#[test]
fn req_rnd_036_the_picture_is_that_of_the_headless_renderer() {
    let scene = scene();
    let (position, rotation) = eye();
    // The same camera as an entity of the scene.
    let mut with_camera = scene.clone();
    let camera = with_camera.spawn("Camera").position_vec(position);
    camera.rotation(rotation).camera(lens()).build();

    for (name, config) in [("default", RenderConfig::default()), ("past", with_past())] {
        let mut caller = require_gpu!(Caller::new(config.clone()));
        caller.show(&scene);
        caller.renderer.look_from(position, rotation, lens());
        let picture = caller.draw(FRAMES);

        let (scene, (width, height)) = (with_camera.clone(), SIZE);
        let mut headless =
            HeadlessRenderer::new(scene, config.clone(), width, height).expect("a renderer");
        let expected = headless.render(FRAMES).expect("a picture");
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
        std::fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join(format!("scene_renderer_{name}.png"));
        picture.save(file).expect("saved");
        assert!(picture == expected, "{name}: the two pictures differ");

        // Without a camera of the caller, the camera of the scene is used.
        let mut caller = require_gpu!(Caller::new(config));
        caller.show(&with_camera);
        assert!(
            caller.draw(FRAMES) == expected,
            "{name}: the scene's camera"
        );
    }
}

type Change = fn(&mut SceneDocument);

/// Changes of the scene, one after the other.
fn changes() -> [(&'static str, Change); 8] {
    [
        ("a parent is moved", |scene| {
            scene.entities[1].transform.position.z = 1.5;
        }),
        ("a material is changed", |scene| {
            let green = matte(0.1, 0.8, 0.1);
            let id = scene.entities[1].id;
            scene.set_component(id, "Material", &green).expect("there");
        }),
        ("a light is turned down", |scene| {
            let (id, dim) = (named(scene, "Sun"), sun_light().with_intensity(0.5));
            let set = scene.set_component(id, "DirectionalLight", &dim);
            set.expect("there");
        }),
        ("an entity is disabled", |scene| {
            scene.entities[3].enabled = false;
        }),
        ("an entity is added", |scene| {
            let cube = scene.spawn_cube().position(2.0, 0.5, 2.0);
            cube.material(matte(0.9, 0.9, 0.1)).build();
        }),
        ("fog is added", |scene| {
            let fog = FogSettings {
                enabled: true,
                density: 0.2,
                ..Default::default()
            };
            scene.spawn("Fog").component("FogSettings", &fog).build();
        }),
        ("fog is removed", |scene| {
            scene.entities.pop();
        }),
        ("another scene is opened", |scene| {
            let mut other = SceneDocument::new("Other");
            let cube = other.spawn_cube().position(0.0, 0.5, 0.0);
            cube.material(matte(0.5, 0.5, 0.9)).build();
            *scene = other;
        }),
    ]
}

#[test]
fn req_rnd_036_a_changed_scene_is_drawn_as_a_fresh_one() {
    let mut scene = scene();
    let mut caller = require_gpu!(Caller::new(RenderConfig::default()));
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    caller.show(&scene);
    let mut before = caller.draw(2);
    assert!(Some(&before) == fresh(&scene).as_ref(), "at first");

    for (name, change) in changes() {
        change(&mut scene);
        caller.show(&scene);
        let picture = caller.draw(2);
        assert!(picture != before, "{name}: the picture is as before");
        assert!(Some(&picture) == fresh(&scene).as_ref(), "{name}");
        before = picture;
    }
}

#[test]
fn req_rnd_036_a_scene_that_cannot_be_spawned_leaves_the_one_before() {
    let mut scene = scene();
    let mut caller = require_gpu!(Caller::new(RenderConfig::default()));
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    caller.show(&scene);
    let before = caller.draw(2);

    scene.entities[0].transform.position.y = 5.0;
    scene.entities[1].parent = Some(Uuid::new_v4());
    assert!(caller.renderer.show(&scene).is_err());
    assert!(caller.draw(2) == before, "the picture changed");
}

#[test]
fn req_rnd_036_what_is_not_read_is_returned_when_the_scene_is_spawned() {
    let mut caller = require_gpu!(Caller::new(RenderConfig::default()));
    let mut scene = scene();
    scene.spawn("Player").component("Health", &5).build();
    let warnings = caller.renderer.show(&scene).expect("spawned");
    let named: Vec<&str> = warnings.iter().map(|w| w.component.as_str()).collect();
    assert_eq!(named, ["Health"]);
    assert!(caller.renderer.show(&scene).expect("as before").is_empty());
}

#[test]
fn req_rnd_036_the_size_of_the_pictures_changes() {
    let scene = scene();
    let mut caller = require_gpu!(Caller::new(RenderConfig::default()));
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    caller.show(&scene);
    caller.draw(1);

    // A pane that is closed has no size. The renderer stays as it was.
    caller.renderer.resize(0, 0);
    caller.draw(1);

    let size = (200, 160);
    caller.renderer.resize(size.0, size.1);
    caller.picture = texture(&caller.device, size, FORMAT);
    let picture = caller.draw(2);
    assert_eq!(picture.dimensions(), size);
    caller.renderer.resize(SIZE.0, SIZE.1);
    caller.picture = texture(&caller.device, SIZE, FORMAT);
    assert!(
        Some(caller.draw(2)) == fresh(&scene),
        "back at the first size"
    );
}

#[test]
fn req_rnd_036_files_are_read_from_the_given_folder() {
    let file = split_texture("scene_renderer_root", [255, 0, 0, 255], [0, 0, 255, 255]);
    let file = Path::new(&file);
    let mut scene = SceneDocument::new("Textured");
    let name = file.file_name().and_then(|name| name.to_str());
    let material = vibe_engine::renderer::Material {
        base_color_texture: name.map(str::to_string),
        ..matte(1.0, 1.0, 1.0)
    };
    let cube = scene.spawn_cube().position(0.5, 1.0, 0.0);
    cube.scale(3.0, 3.0, 3.0).material(material).build();

    let root = AssetRoot::new(file.parent().expect("a folder"));
    let mut caller = require_gpu!(Caller::with_root(RenderConfig::default(), root));
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    caller.show(&scene);
    let picture = caller.draw(2);
    let (width, height) = SIZE;
    let left = picture.get_pixel(width * 2 / 5, height / 2).0;
    let right = picture.get_pixel(width * 3 / 5, height / 2).0;
    assert!(
        left[0] > left[2] && right[2] > right[0],
        "{left:?} {right:?}"
    );
}

#[test]
fn req_rnd_036_the_scene_of_an_instance_is_read_from_the_given_folder() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("scene_renderer_source");
    std::fs::create_dir_all(&folder).expect("a folder");
    let mut source = SceneDocument::new("Source");
    let cube = source.spawn_cube().position(0.0, 1.0, 0.0);
    cube.material(matte(0.9, 0.1, 0.1)).build();
    source.save(folder.join("cube.vscene")).expect("saved");

    let config = RenderConfig::default();
    let mut caller = require_gpu!(Caller::with_root(config, AssetRoot::new(&folder)));
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    let mut scene = SceneDocument::new("Instances");
    caller.show(&scene);
    let empty = caller.draw(1);
    let instance = EntityData::new("Cube").with_instance("cube.vscene");
    scene.entities.push(instance);
    caller.show(&scene);
    assert!(caller.draw(1) != empty, "the instance is not drawn");
}
