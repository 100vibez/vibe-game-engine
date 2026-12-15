//! Sprites whose picture is not there yet, or failed (REQ-RND-044, criterion 6).

use std::io::Cursor;
use std::time::Duration;

use image::{ImageFormat, Rgba, RgbaImage};
use vibe_assets::{AssetNames, Assets, EncodedImage, LoadState, Sheet};
use vibe_core::ecs::{Entity, World};
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Camera, RenderConfig, Smoothing, Sprite, Tonemapping};

use super::RenderState;
use crate::asset_loading::Stores;
use crate::render::capture::read_texture;
use crate::render::extraction::extract_scene_data;
use crate::render::{test_gpu, TextureSettings};
use crate::sprite_animation::SpriteAnimation;

const SIZE: u32 = 32;
const BLACK: [u8; 3] = [0; 3];
const WHITE: [u8; 3] = [255; 3];

/// A black world with a camera in which a unit is a pixel, and one sprite in the middle.
struct Stage {
    state: RenderState,
    target: wgpu::Texture,
    world: World,
}

impl Stage {
    fn new(sprite: Sprite) -> Option<Self> {
        let context = test_gpu::headless(SIZE, SIZE)?;
        let mut config = RenderConfig {
            smoothing: Smoothing::None,
            tonemapping: Tonemapping::None,
            ..Default::default()
        };
        config.debug.uniform_sky = Some(0.0);
        let target = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Sprite Test Output"),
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
        let mut world = World::new();
        let camera = Camera::orthographic(SIZE as f32, 0.1, 100.0);
        world.spawn((Transform::from_xyz(0.0, 0.0, 10.0), camera));
        world.spawn((Transform::default(), sprite));
        Some(Self {
            state,
            target,
            world,
        })
    }

    /// Draws a frame, and returns the colour in the middle of the sprite.
    fn draw(&mut self) -> [u8; 3] {
        compute_global_transforms(&mut self.world);
        let scene = extract_scene_data(&mut self.world, (1, 1));
        let view = self.target.create_view(&Default::default());
        self.state
            .render_graph_frame(&view, &scene, Stores::of(&self.world), 1.0 / 60.0)
            .expect("the frame is drawn");
        self.state.next_frame();
        let context = &self.state.context;
        let picture = read_texture(&context.device, &context.queue, &self.target);
        let [r, g, b, _] = picture.expect("a picture").get_pixel(SIZE / 2, SIZE / 2).0;
        [r, g, b]
    }

    /// The store of the assets of one kind, with what became of the one in `file`.
    fn finish<T: Send + Sync + 'static>(&mut self, file: &str, asset: Option<T>) {
        let names = self.world.resource::<AssetNames>();
        let handle = names.find::<T>(file).expect("a handle");
        let mut assets = Assets::<T>::default();
        match asset {
            Some(asset) => {
                assets.insert_with_id(handle.id(), asset);
            }
            None => {
                let failed = LoadState::Failed("not there".to_owned());
                assets.set_load_state(&handle, failed);
            }
        }
        self.world.insert_resource(assets);
    }
}

fn red() -> EncodedImage {
    let mut bytes = Cursor::new(Vec::new());
    RgbaImage::from_pixel(8, 8, Rgba([255, 0, 0, 255]))
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("a PNG in memory");
    EncodedImage::new(bytes.into_inner()).expect("a picture")
}

/// Nothing is drawn while the file is read, and while a thread makes the texture of it.
#[test]
fn req_rnd_044_a_sprite_is_drawn_when_its_picture_is_there() {
    let sprite = Sprite::new("late.png").with_pixels_per_unit(0.25);
    let Some(mut stage) = Stage::new(sprite) else {
        return;
    };
    stage.state.take_copies_within(Duration::ZERO);
    assert_eq!(stage.draw(), BLACK, "the file is read");
    stage.finish("late.png", Some(red()));
    // Each frame shows the picture or nothing, and never the white one.
    for _ in 0..5000 {
        match stage.draw() {
            BLACK => std::thread::sleep(Duration::from_millis(1)),
            [red, green, blue] => {
                assert!(red >= 254 && [green, blue] == [0; 2], "not red");
                return;
            }
        }
    }
    panic!("the sprite never appeared");
}

#[test]
fn req_rnd_044_a_sprite_whose_picture_failed_is_white() {
    let sprite = Sprite::new("gone.png").with_pixels_per_unit(0.25);
    let Some(mut stage) = Stage::new(sprite) else {
        return;
    };
    assert_eq!(stage.draw(), BLACK, "the file is looked for");
    stage.finish::<EncodedImage>("gone.png", None);
    assert_eq!(stage.draw(), WHITE);
}

/// The sheet says which picture the sprite shows, so a sprite without one waits for it too.
#[test]
fn req_rnd_044_a_sprite_without_a_picture_waits_for_its_sheet() {
    let sprite = Sprite::default().with_pixels_per_unit(0.25);
    let Some(mut stage) = Stage::new(sprite) else {
        return;
    };
    assert_eq!(stage.draw(), WHITE, "it waits for nothing");
    let entity = stage.world.query::<(Entity, &Sprite)>();
    let entity = { entity }.iter(&stage.world).next().expect("the sprite").0;
    let animation = SpriteAnimation::new("gone.vsheet", "walk");
    stage.world.insert(entity, animation);
    assert_eq!(stage.draw(), BLACK, "the sheet is read");
    stage.finish::<Sheet>("gone.vsheet", None);
    assert_eq!(stage.draw(), WHITE, "the sheet failed");
}
