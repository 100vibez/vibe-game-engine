//! The depth of a picture, for a program that draws over it (REQ-RND-037).

use std::sync::mpsc;

use vibe_engine::advanced::math::camera::rh::proj::directx;
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::advanced::Uuid;
use vibe_engine::math::{Mat4, Vec3};
use vibe_engine::renderer::{
    IndirectLight, Material, RenderConfig, Smoothing, OBJECT_DEPTH_FORMAT,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::{cast_shadows, matte, require_gpu, sun_light, TestScene, HEIGHT, WIDTH};
use crate::models;
use crate::scene_renderer::{eye, lens, named, Caller, SIZE};

/// The value of a pixel that shows nothing.
const FAR: f32 = 1.0;

/// A depth texture of the caller, of a size that need not be that of the picture.
struct Depth {
    texture: wgpu::Texture,
    size: (u32, u32),
}

impl Depth {
    fn new(caller: &Caller, size: (u32, u32)) -> Self {
        let texture = caller.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth of the caller"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OBJECT_DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self { texture, size }
    }

    /// Draws the depth of the solid things, or of some entities.
    fn draw(&self, caller: &mut Caller, entities: Option<&[Uuid]>) -> Vec<f32> {
        let view = self.texture.create_view(&Default::default());
        match entities {
            Some(entities) => caller.renderer.draw_depth_of(&view, entities),
            None => caller.renderer.draw_depth(&view),
        }
        self.read(caller)
    }

    fn read(&self, caller: &Caller) -> Vec<f32> {
        let (width, height) = self.size;
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = caller.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = caller.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            self.texture.size(),
        );
        caller.queue.submit([encoder.finish()]);
        let (send, done) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        let waited = caller.device.poll(wgpu::PollType::wait_indefinitely());
        waited.expect("the copy is done");
        done.recv().expect("an answer").expect("a mapped buffer");
        let data = buffer.slice(..).get_mapped_range().expect("mapped");
        let rows = data.chunks(row as usize);
        let pixels = rows.flat_map(|line| line[..(width * 4) as usize].to_vec());
        let bytes: Vec<u8> = pixels.collect();
        let numbers = bytes.as_chunks::<4>().0.iter();
        numbers.map(|bytes| f32::from_le_bytes(*bytes)).collect()
    }
}

/// The pixel of a point of the world in a depth texture of a size, and its depth there. The
/// texture shows what the picture shows, at any size.
fn project(point: Vec3, (width, height): (u32, u32)) -> (usize, f32) {
    let (position, rotation) = eye();
    let view = Mat4::from_rotation_translation(rotation, position).inverse();
    let projection = directx::perspective(0.9, SIZE.0 as f32 / SIZE.1 as f32, 0.2, 300.0);
    let at = (projection * view).project_point3(point);
    let x = ((at.x * 0.5 + 0.5) * width as f32) as u32;
    let y = ((0.5 - at.y * 0.5) * height as f32) as u32;
    ((y * width + x) as usize, at.z)
}

/// A wall, a ball behind it, a pane of glass on the left and a model with holes on the right.
fn scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Depth");
    let wall = scene.spawn("Wall").mesh_cube().position(0.0, 1.0, 0.0);
    wall.material(matte(0.6, 0.6, 0.6)).build();
    let ball = scene.spawn("Ball").mesh_sphere().position(0.0, 1.0, -2.0);
    ball.uniform_scale(2.0)
        .material(matte(0.8, 0.2, 0.2))
        .build();
    let glass = Material {
        base_color: vibe_engine::math::Vec4::new(0.2, 0.4, 0.9, 0.4),
        ..Default::default()
    };
    let pane = scene.spawn("Glass").mesh_cube().position(-2.0, 1.0, 0.0);
    pane.material(glass).build();
    // The left square is cut away, and the right one is solid.
    let cut = |alpha: f32| {
        serde_json::json!({
            "alphaMode": "MASK", "alphaCutoff": 0.5,
            "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.8, 0.1, alpha]}
        })
    };
    let content = serde_json::json!({ "materials": [cut(0.0), cut(1.0)] });
    let model = models::write_gltf("scene_depth", content);
    let holes = scene.spawn("Holes").position(2.2, 1.0, 0.0);
    holes.uniform_scale(0.5).mesh_asset(&model).build();
    scene
}

fn caller(config: RenderConfig) -> Option<Caller> {
    let mut caller = Caller::new(config)?;
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    Some(caller)
}

#[test]
fn req_rnd_037_the_depth_is_that_of_the_solid_things_in_the_picture() {
    let mut caller = require_gpu!(caller(RenderConfig::default()));
    caller.show(&scene());
    let before = caller.draw(1);

    // The same at the size of the picture and at another one.
    for size in [SIZE, (640, 480)] {
        let depth = Depth::new(&caller, size).draw(&mut caller, None);
        let assert_at = |point: Vec3, expected: Option<f32>, what: &str| {
            let (pixel, z) = project(point, size);
            let expected = expected.unwrap_or(z);
            let found = depth[pixel];
            assert!(
                (found - expected).abs() < 2e-4,
                "{what}: {found} {expected}"
            );
        };
        assert_at(Vec3::new(0.0, 1.0, 0.5), None, "the front of the wall");
        assert_at(Vec3::new(0.0, 3.0, 0.0), Some(FAR), "nothing");
        assert_at(
            Vec3::new(-2.0, 1.0, 0.5),
            Some(FAR),
            "glass hides nothing behind it",
        );
        assert_at(Vec3::new(1.7, 1.0, 0.0), Some(FAR), "a hole of a material");
        assert_at(Vec3::new(2.7, 1.0, 0.0), None, "the solid part beside it");
    }
    assert!(caller.draw(1) == before, "the depth changed the picture");
}

/// The depth that belongs to a picture without a window gives back the places in it.
#[test]
fn the_depth_of_a_picture_without_a_window_is_that_of_its_solid_things() {
    let target = Vec3::new(0.0, 0.5, 0.0);
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 6.0), target);
    scene.cube(target, Vec3::ONE, matte(0.8, 0.3, 0.2));
    let mut renderer = require_gpu!(scene.renderer(&RenderConfig::default()));
    let before = renderer.render(2).expect("a picture");
    let depth = renderer.depth().expect("its depth");
    let view = look_at_mat4(scene.eye, scene.target, Vec3::Y);
    let projection = directx::perspective(60_f32.to_radians(), 16.0 / 9.0, 0.1, 1000.0);
    for place in [Vec3::new(0.2, 0.6, 0.5), Vec3::new(2.0, 0.0, 1.0)] {
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        let expected = (projection * view).project_point3(place).z;
        let found = depth[(y * WIDTH + x) as usize];
        assert!(
            (found - expected).abs() < 2e-4,
            "{place}: {found} {expected}"
        );
    }
    assert_eq!(depth.len(), (WIDTH * HEIGHT) as usize);
    assert_eq!(depth[0], FAR, "the sky");
    assert_eq!(renderer.render(1).expect("a picture"), before);
}

/// What remembers earlier frames does not notice that the depth was read, and the work of
/// the frame is counted without it.
#[test]
fn reading_the_depth_changes_no_picture_that_follows() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 6.0), Vec3::ZERO);
    scene.cube(Vec3::Y * 0.5, Vec3::ONE, matte(0.8, 0.3, 0.2));
    scene.sun(sun_light());
    let mut config = RenderConfig {
        smoothing: Smoothing::Temporal,
        indirect_light: IndirectLight::Probes,
        ..RenderConfig::default()
    };
    cast_shadows(&mut config);
    let mut reads = require_gpu!(scene.renderer(&config));
    let mut plain = scene.renderer(&config).expect("there is a GPU");
    assert!(reads.depth().is_err(), "there is no picture yet");
    for frame in 0..12 {
        let picture = reads.render(1).expect("a picture");
        assert!(picture == plain.render(1).expect("a picture"), "{frame}");
        reads.depth().expect("its depth");
        assert_eq!(reads.frame_counts(), plain.frame_counts());
    }
}

#[test]
fn req_rnd_037_the_depth_of_an_entity_is_its_whole_shape() {
    let mut caller = require_gpu!(caller(RenderConfig::default()));
    let all = scene();
    caller.show(&all);
    caller.draw(1);
    let target = Depth::new(&caller, SIZE);
    let of = |name| [named(&all, name)];

    // The ball is hidden by the wall in part, and its shape is whole.
    let ball = target.draw(&mut caller, Some(&of("Ball")));
    let glass = target.draw(&mut caller, Some(&of("Glass")));
    let both = [of("Ball"), of("Glass")].concat();
    let both = target.draw(&mut caller, Some(&both));
    let nothing = target.draw(&mut caller, Some(&[Uuid::new_v4()]));
    assert!(nothing.iter().all(|depth| *depth == FAR));
    let (middle, _) = project(Vec3::new(-2.0, 1.0, 0.5), SIZE);
    assert!(glass[middle] < FAR, "what is transparent has a shape");
    let nearest = |(a, b): (&f32, &f32)| a.min(*b);
    let expected: Vec<f32> = ball.iter().zip(&glass).map(nearest).collect();
    assert_eq!(both, expected);

    let mut alone = all.clone();
    let id = named(&all, "Ball");
    alone.entities.retain(|entity| entity.id == id);
    caller.show(&alone);
    caller.draw(1);
    assert_eq!(target.draw(&mut caller, None), ball);
}

#[test]
fn req_rnd_037_temporal_anti_aliasing_does_not_move_the_depth() {
    let mut still = require_gpu!(caller(RenderConfig::default()));
    let mut mixed = require_gpu!(caller(RenderConfig {
        smoothing: Smoothing::Temporal,
        ..Default::default()
    }));
    let scene = scene();
    still.show(&scene);
    mixed.show(&scene);
    still.draw(1);
    let expected = Depth::new(&still, SIZE).draw(&mut still, None);
    let target = Depth::new(&mixed, SIZE);
    for frame in 0..4 {
        mixed.draw(1);
        assert_eq!(target.draw(&mut mixed, None), expected, "frame {frame}");
    }
}
