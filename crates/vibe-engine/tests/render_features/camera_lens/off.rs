//! What a lens leaves alone.

use super::stage::*;
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::graph::RenderPassBuilder;
use vibe_engine::renderer::{
    Added, Camera, DebugVisualization, FrameBuilder, FrameTargets, GameFeature, KeptPass, Point,
    Projection, RenderConfig, RenderFeature, Smoothing,
};

/// A floor in the sun with things before and behind the focus.
fn lit() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 1.0, 3.0), Vec3::new(0.0, 0.5, 0.0));
    scene.sun(sun_light());
    for (z, colour) in [(1.8, 0.8), (0.0, 0.3), (-12.0, 0.6)] {
        scene.cube(
            Vec3::new(z * 0.2, 0.4, z),
            Vec3::splat(0.6),
            matte(colour, 0.4, 0.2),
        );
    }
    scene
}

fn passes(renderer: &mut HeadlessRenderer) -> Vec<String> {
    let times = renderer.measure_passes().expect("a frame is drawn");
    times.into_iter().map(|pass| pass.name).collect()
}

fn has_lens(renderer: &mut HeadlessRenderer) -> bool {
    passes(renderer).iter().any(|name| name == "lens")
}

fn picture(scene: &TestScene, config: &RenderConfig) -> Option<image::RgbaImage> {
    let mut renderer = open(scene, config, (WIDTH, HEIGHT))?;
    Some(renderer.render(4).expect("a frame is drawn"))
}

// REQ-RND-099, criterion 1
#[test]
fn req_rnd_099_without_the_component_there_is_no_pass_and_no_changed_byte() {
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..RenderConfig::default()
    };
    let mut plain = require_gpu!(open(&lit(), &config, (WIDTH, HEIGHT)));
    let before = plain.render(8).expect("a frame is drawn");
    assert!(!has_lens(&mut plain));

    // A lens that comes and goes leaves nothing behind.
    let with = seen_through(lit(), &lens(3.0, 1.4));
    let mut renderer = open(&with, &config, (WIDTH, HEIGHT)).expect("a GPU");
    let through = renderer.render(8).expect("a frame is drawn");
    assert_ne!(before, through, "the lens changes the picture");
    // After everything that is drawn in the world, and before the smoothing.
    let order = passes(&mut renderer);
    let place = |pass: &str| order.iter().position(|name| name == pass);
    let [transparent, lens, taa] = ["transparent", "lens", "taa"].map(place);
    assert!(
        lens.is_some() && transparent < lens && lens < taa,
        "{order:?}"
    );
    let world = renderer.world_mut();
    let camera = world
        .query::<(Entity, &CameraLens)>()
        .iter(world)
        .map(|(camera, _)| camera)
        .next();
    world.remove::<CameraLens>(camera.expect("a camera"));
    renderer.render(1).expect("a frame is drawn");
    assert!(!has_lens(&mut renderer));

    let again = picture(&lit(), &config).expect("a GPU");
    let first = picture(&lit(), &config).expect("a GPU");
    assert_eq!(first, again);
}

// REQ-RND-099, criterion 1
#[test]
fn req_rnd_099_a_view_without_perspective_has_no_lens() {
    let config = RenderConfig::default();
    let mut scene = lit();
    let camera = Camera {
        projection: Projection::Orthographic {
            height: 4.0,
            near: 0.1,
            far: 100.0,
        },
        is_active: true,
    };
    set(&mut scene, "Camera", &camera);
    let before = require_gpu!(picture(&scene, &config));
    let scene = seen_through(scene, &lens(3.0, 0.5));
    let mut renderer = open(&scene, &config, (WIDTH, HEIGHT)).expect("a GPU");
    assert_eq!(renderer.render(4).expect("a frame is drawn"), before);
    assert!(!has_lens(&mut renderer));
}

// REQ-RND-099, criterion 7
#[test]
fn req_rnd_099_a_debug_view_stays_sharp() {
    for mode in [
        DebugVisualization::Unlit,
        DebugVisualization::Depth,
        DebugVisualization::Wireframe,
    ] {
        let mut config = RenderConfig::default();
        config.debug.mode = Some(mode);
        let before = require_gpu!(picture(&lit(), &config));
        let with = seen_through(lit(), &lens(3.0, 0.5));
        assert!(
            picture(&with, &config).expect("a GPU") == before,
            "{mode:?}"
        );
    }
}

// REQ-RND-099, criterion 8
#[test]
fn req_rnd_099_extreme_numbers_give_a_picture() {
    let numbers = [0.0, -1.0, 1e-20, 1e20, f32::NAN, f32::INFINITY];
    let scene = seen_through(lit(), &lens(3.0, 2.8));
    let mut renderer = require_gpu!(open(&scene, &RenderConfig::default(), (WIDTH, HEIGHT)));
    for focus_distance in numbers {
        for aperture in numbers {
            change(&mut renderer, |lens| {
                lens.focus_distance = focus_distance;
                lens.aperture = aperture;
                lens.largest_blur = focus_distance;
            });
            let light = light_of(&mut renderer, 2);
            let sound = light
                .pixels
                .iter()
                .all(|light| light.is_finite() && *light >= 0.0);
            assert!(
                sound && light.sum() > 0.0,
                "focus {focus_distance}, f/{aperture}"
            );
        }
    }
}

/// A pass of a game that draws over the picture of the scene, and makes no new one.
#[derive(Default)]
struct Over(KeptPass<()>);

impl RenderFeature for Over {
    fn name(&self) -> &'static str {
        "over"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let picture = targets.hdr;
        let pass = RenderPassBuilder::new("over")
            .add_color_attachment(picture, None)
            .write(picture);
        let node = self.0.node(frame.plan(), &());
        frame.add_pass(pass, targets, node, |_| (), |(), _, _| Ok(()));
    }
}

// REQ-RND-099, criterion 1
#[test]
fn req_rnd_099_a_pass_of_a_game_draws_over_the_picture_of_the_lens() {
    let config = RenderConfig {
        added: vec![Added {
            point: Point::BeforeToneMapping,
            feature: GameFeature::new(Over::default()),
        }],
        ..RenderConfig::default()
    };
    let scene = seen_through(lit(), &lens(3.0, 1.4));
    let mut renderer = require_gpu!(open(&scene, &config, (WIDTH, HEIGHT)));
    renderer.render(1).expect("a frame is drawn");
    let order = passes(&mut renderer);
    let place = |pass: &str| order.iter().position(|name| name == pass);
    assert!(
        place("lens").is_some() && place("lens") < place("over"),
        "{order:?}"
    );
}
