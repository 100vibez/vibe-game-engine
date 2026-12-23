//! Tests of the picture that stays during a change (REQ-SCENE-045, criterion 4). Without a
//! GPU those that draw are skipped, unless `VIBE_REQUIRE_GPU` is set.

use glam::{Vec3, Vec4};
use image::RgbaImage;
use vibe_core::ecs::Entity;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{
    Camera, IndirectLight, Material, Mesh, RenderConfig, Smoothing, TextLook, TextOnScreen,
    Tonemapping,
};

use super::*;
use crate::render::capture::read_texture;
use crate::render::extraction::extract_scene_data;
use crate::render::{test_gpu, TextureSettings};

const SIZE: u32 = 64;
const RED: Vec3 = Vec3::X;
const GREEN: Vec3 = Vec3::Y;

/// A world that is one glowing wall, and the texture it is drawn into.
struct Stage {
    state: RenderState,
    world: World,
    wall: Entity,
    output: wgpu::Texture,
}

impl Stage {
    fn new() -> Option<Self> {
        Self::with_light(IndirectLight::SkyOnly)
    }

    fn with_light(indirect_light: IndirectLight) -> Option<Self> {
        let context = test_gpu::headless(SIZE, SIZE)?;
        let mut config = RenderConfig {
            smoothing: Smoothing::None,
            tonemapping: Tonemapping::None,
            indirect_light,
            ..Default::default()
        };
        config.debug.uniform_sky = Some(0.0);
        let output = output(&context, SIZE);
        let settings = TextureSettings::default();
        let state = RenderState::from_context(context, config, &settings).expect("state");
        let mut world = World::new();
        let camera = Camera::orthographic(10.0, 0.1, 100.0);
        world.spawn((Transform::from_xyz(0.0, 0.0, 10.0), camera));
        let wall = world.spawn((Transform::default(), Mesh::cube(), glowing(RED)));
        let mut stage = Self {
            state,
            world,
            wall,
            output,
        };
        stage
            .world
            .insert(wall, Transform::from_scale(Vec3::new(8.0, 8.0, 1.0)));
        Some(stage)
    }

    fn glow(&mut self, color: Vec3) {
        self.world.insert(self.wall, glowing(color));
    }

    fn draw(&mut self, usage: PictureUse) -> RgbaImage {
        compute_global_transforms(&mut self.world);
        let scene = extract_scene_data(&mut self.world, self.state.dimensions());
        let view = self.output.create_view(&Default::default());
        self.state.use_picture(usage);
        self.state
            .render_graph_frame(&view, &scene, Stores::of(&self.world), 1.0 / 60.0)
            .expect("the frame is drawn");
        self.state.next_frame();
        let context = &self.state.context;
        read_texture(&context.device, &context.queue, &self.output).expect("a picture")
    }
}

fn glowing(color: Vec3) -> Material {
    Material::emissive(Vec4::new(0.0, 0.0, 0.0, 1.0), color, 1.0)
}

fn output(context: &vibe_renderer::RenderContext, size: u32) -> wgpu::Texture {
    context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Kept Picture Test Output"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: context.surface_format(),
        usage: context.surface_config.usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The colour in the middle, as which of red and green is the brighter.
fn is_red(picture: &RgbaImage) -> bool {
    let [red, green, ..] = middle(picture);
    assert_ne!(red, green, "neither wall is seen");
    red > green
}

fn middle(picture: &RgbaImage) -> [u8; 4] {
    picture
        .get_pixel(picture.width() / 2, picture.height() / 2)
        .0
}

#[test]
fn req_scene_045_the_kept_picture_covers_the_new_scene_until_it_is_shown() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let before = stage.draw(PictureUse::Shown);
    assert!(is_red(&before));
    assert!(stage.state.kept_texture().is_none());

    let kept = stage.draw(PictureUse::Kept);
    assert!(kept == before, "keeping a picture changes nothing in it");
    let texture = stage.state.kept_texture();
    stage.draw(PictureUse::Kept);
    assert_eq!(
        stage.state.kept_texture(),
        texture,
        "one texture for all frames"
    );
    stage.glow(GREEN);
    for _ in 0..2 {
        let covered = stage.draw(PictureUse::Covered);
        assert!(covered == before, "the new scene is seen");
    }

    assert!(!is_red(&stage.draw(PictureUse::Shown)));
    assert!(stage.state.kept_texture().is_none(), "the memory is free");
}

#[test]
fn req_scene_045_what_is_on_the_screen_is_drawn_over_the_kept_picture() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let kept = stage.draw(PictureUse::Kept);
    let mut look = TextLook::default();
    look.size = 40.0;
    let text = TextOnScreen::new("MMM").with_look(look);
    stage.world.spawn(text);
    let covered = stage.draw(PictureUse::Covered);
    assert!(covered != kept, "the text is not drawn");
}

#[test]
fn req_scene_045_a_resize_keeps_the_picture() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.draw(PictureUse::Kept);
    stage.glow(GREEN);
    stage.state.context.resize(SIZE * 2, SIZE * 2);
    stage.state.resize(SIZE * 2, SIZE * 2);
    stage.output = output(&stage.state.context, SIZE * 2);
    let covered = stage.draw(PictureUse::Covered);
    assert!(is_red(&covered));
    let kept_corner = covered.get_pixel(2, 2).0;
    assert_eq!(
        kept_corner[0], 0,
        "the wall fills the same part of the window"
    );
}

/// The frames until each probe has measured 12 times, drawn for `usage`.
fn frames_of_light(usage: PictureUse) -> Option<u32> {
    let mut stage = Stage::with_light(IndirectLight::Probes)?;
    // Large enough for more probes than a frame measures.
    let floor = Transform::from_scale(Vec3::new(40.0, 1.0, 40.0));
    stage.world.insert(stage.wall, floor);
    // Unseen frames without light come first, while the shaders are made.
    stage.draw(usage);
    while stage.state.waits_for_shaders() {
        std::thread::sleep(std::time::Duration::from_millis(1));
        stage.draw(usage);
    }
    for frame in 2..2000 {
        stage.draw(usage);
        if stage.state.missing(&stage.world).rounds >= Some(12) {
            return Some(frame);
        }
    }
    panic!("the light is measured");
}

#[test]
fn req_scene_045_the_light_of_an_unseen_scene_is_measured_in_fewer_frames() {
    let Some(seen) = frames_of_light(PictureUse::Shown) else {
        return;
    };
    let unseen = frames_of_light(PictureUse::Covered).expect("a GPU");
    assert!(
        seen >= 24,
        "more probes than a frame measures: {seen} frames"
    );
    assert!(unseen * 3 < seen, "{unseen} frames in place of {seen}");
}

#[test]
fn req_scene_045_without_a_picture_the_new_scene_is_covered_in_black() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let covered = stage.draw(PictureUse::Covered);
    assert_eq!(middle(&covered)[..3], [0, 0, 0]);
}

#[test]
fn req_scene_045_a_second_change_while_one_is_held_keeps_the_first_picture() {
    let mut world = World::new();
    assert_eq!(PictureUse::next(&mut world), PictureUse::Shown);
    world.insert_resource(PictureWanted);
    assert_eq!(PictureUse::next(&mut world), PictureUse::Kept);
    assert_eq!(PictureUse::next(&mut world), PictureUse::Shown);
    let request = crate::Scenes::default().load(crate::SceneSource::Embedded("{}"));
    world.insert_resource(HeldScene::new(request));
    world.insert_resource(PictureWanted);
    assert_eq!(PictureUse::next(&mut world), PictureUse::Covered);
    world.remove_resource::<HeldScene>();
    assert_eq!(
        PictureUse::next(&mut world),
        PictureUse::Shown,
        "the wish is taken"
    );
}
