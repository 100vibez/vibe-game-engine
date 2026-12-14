//! The frames of a moving body on the GPU (REQ-PHYS-003, criterion 2): the pictures, with
//! their motion vectors, and the work that a body at rest causes.

use image::RgbaImage;
use vibe_core::systems::compute_global_transforms;
use vibe_renderer::work::FrameCounts;
use vibe_renderer::{QualityTier, RenderConfig, Smoothing, SunShadows};

use super::*;
use crate::asset_loading::Stores;
use crate::render::capture::read_texture;
use crate::render::state::RenderState;
use crate::render::{test_gpu, TextureSettings};

const SIZE: u32 = 96;

/// A renderer without a window, and the texture it draws into.
struct Renderer {
    state: RenderState,
    target: wgpu::Texture,
}

impl Renderer {
    fn new() -> Option<Self> {
        let context = test_gpu::headless(SIZE, SIZE)?;
        let config = RenderConfig {
            smoothing: Smoothing::Temporal,
            sun_shadows: SunShadows::of(QualityTier::High),
            ..Default::default()
        };
        let target = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Step Poses Test Output"),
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
        let settings = TextureSettings::default();
        let mut state = RenderState::from_context(context, config, &settings).expect("state");
        state.wait_for_copies();
        Some(Self { state, target })
    }

    fn draw(&mut self, world: &World, scene: &ExtractedSceneData) -> FrameCounts {
        let view = self.target.create_view(&Default::default());
        self.state
            .render_graph_frame(&view, scene, Stores::of(world), FRAME.as_secs_f32())
            .expect("the frame is drawn");
        self.state.next_frame();
        self.state.frame_counts()
    }

    fn picture(&self) -> RgbaImage {
        let context = &self.state.context;
        read_texture(&context.device, &context.queue, &self.target).expect("a picture")
    }
}

/// A floor, a sun that casts shadows and a camera.
fn stage(world: &mut World) {
    let floor = Transform::from_xyz(0.0, -1.0, 0.0).with_scale(Vec3::new(20.0, 0.2, 20.0));
    world.spawn((floor, picture()));
    let down = Vec3::new(0.3, -1.0, 0.2).normalize();
    let sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(true);
    world.spawn((Transform::default(), sun));
    world.spawn((Transform::from_xyz(0.0, 1.0, 6.0), Camera::default()));
}

/// A frame with physics is, to the byte, the frame of a world without it in which the
/// objects stand where they are drawn. Temporal anti-aliasing mixes the frames with the
/// motion vectors, so these follow the drawn places of two frames too, and the shadows
/// follow the drawn places.
#[test]
fn req_phys_003_the_picture_and_its_motion_follow_the_drawn_poses() {
    let (Some(mut with), Some(mut without)) = (Renderer::new(), Renderer::new()) else {
        return;
    };
    let mut app = app();
    stage(app.world_mut());
    let body = mover(&mut app, RigidBodyType::Dynamic);
    app.world_mut()
        .insert(body, Velocity::linear(Vec3::X * 2.0));
    let mut plain = World::new();
    stage(&mut plain);
    let copy = plain.spawn((Transform::default(), picture()));

    let (mut between, mut pictures) = (0, Vec::new());
    for _ in 0..24 {
        let scene = frame(&mut app, FRAME);
        let place = position(drawn(&scene, body));
        between += u32::from(place != transform(&app, body).position);
        with.draw(app.world(), &scene);

        *plain.get_mut::<Transform>(copy).expect("a transform") = Transform::from_position(place);
        compute_global_transforms(&mut plain);
        let scene = extract_scene_data(&mut plain, (1, 1));
        without.draw(&plain, &scene);

        let picture = with.picture();
        assert!(picture == without.picture(), "the pictures differ");
        pictures.push(picture);
    }
    assert!(between > 15, "{between} frames between two steps");
    assert!(
        pictures[20] != pictures[21],
        "the body moves in the picture"
    );
}

/// The stage with three bodies at rest: one that is dynamic, one that is kinematic by
/// position, and the one that is given back, which has a parent.
fn bodies_at_rest() -> (App, Entity) {
    let mut app = app();
    stage(app.world_mut());
    let body = |x: f32, kind: RigidBodyType| {
        let place = Transform::from_xyz(x, 0.0, 0.0);
        (place, kind, Collider::sphere(0.5), picture())
    };
    let world = app.world_mut();
    let group = world.spawn(Transform::default());
    world.spawn(body(-2.0, RigidBodyType::Dynamic));
    world.spawn(body(2.0, RigidBodyType::KinematicPositionBased));
    let under = world.spawn((body(0.0, RigidBodyType::Dynamic), Parent(group)));
    (app, under)
}

/// The work of each of the next frames of an app.
fn counts(renderer: &mut Renderer, app: &mut App, frames: u32) -> Vec<FrameCounts> {
    let mut count = || {
        let scene = frame(app, FRAME);
        renderer.draw(app.world(), &scene)
    };
    (0..frames).map(|_| count()).collect()
}

/// Bodies at rest cost the GPU what the same objects cost without physics.
#[test]
fn req_phys_003_a_body_at_rest_uploads_nothing_and_draws_no_shadow_map() {
    let (Some(mut with), Some(mut without)) = (Renderer::new(), Renderer::new()) else {
        return;
    };
    let (mut app, _) = bodies_at_rest();
    let mut plain = World::new();
    stage(&mut plain);
    for x in [-2.0, 2.0, 0.0] {
        plain.spawn((Transform::from_xyz(x, 0.0, 0.0), picture()));
    }

    for counts in counts(&mut with, &mut app, 8) {
        compute_global_transforms(&mut plain);
        let scene = extract_scene_data(&mut plain, (1, 1));
        assert_eq!(counts, without.draw(&plain, &scene));
    }
}

/// While a body moves, each frame costs its upload and its shadow. A pause ends that. The body
/// counts as a moving object for 30 frames more (REQ-RND-018), and then a frame costs what it
/// did before.
#[test]
fn req_phys_003_a_pause_ends_the_work_for_a_body_that_moves() {
    let Some(mut renderer) = Renderer::new() else {
        return;
    };
    let (mut app, body) = bodies_at_rest();
    let still = counts(&mut renderer, &mut app, 8)[7];

    app.world_mut()
        .insert(body, Velocity::linear(Vec3::X * 0.5));
    let moving = counts(&mut renderer, &mut app, 12);
    for counts in &moving[6..] {
        assert!(counts.uploaded_bytes > still.uploaded_bytes, "{counts:?}");
        assert!(counts.draw_calls > still.draw_calls, "{counts:?}");
    }

    app.world_mut().resource_mut::<PhysicsConfig>().paused = true;
    for counts in &counts(&mut renderer, &mut app, 42)[36..] {
        assert_eq!(counts.draw_calls, still.draw_calls);
        assert_eq!(counts.uploaded_bytes, still.uploaded_bytes);
    }
}
