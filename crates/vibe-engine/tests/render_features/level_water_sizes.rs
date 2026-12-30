//! What the mirror of level water leaves out for its size (REQ-RND-093, criterion 7).

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, RenderConfig, Surface, WaterReflection,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const MIRROR: WaterReflection = WaterReflection::MirroredView;
const COARSE: WaterReflection = WaterReflection::CoarseMirroredView;

fn still_water(scene: &mut TestScene, size: f32, is_water: bool) {
    let sheet = scene.doc.spawn_plane().scale(size, 1., size);
    let sheet = sheet.material(Material {
        roughness: 0.04,
        ..matte(0., 0., 0.)
    });
    if is_water {
        sheet.component("LevelWater", &LevelWater { ripples: 0. })
    } else {
        sheet
    }
    .build();
}

/// The pixels of the water at the right edge of the picture that are redder than anything else,
/// for a ball of this radius that stands there.
fn red_at_the_edge(surface: Surface, mirror: WaterReflection, radius: f32) -> Option<usize> {
    let mut scene = TestScene::new(Vec3::new(0., 3., 10.), Vec3::new(0., 3., 0.));
    still_water(&mut scene, 300., true);
    let ball = Vec3::new(90.212_04, 5.159_88, -90.);
    scene.sphere(ball, 2. * radius, matte(1., 0., 0.));
    let down = Vec3::new(0.6, -0.1, -1.).normalize();
    scene.sun(DirectionalLight::new(down, Vec3::ONE).with_intensity(20.));
    let mut config = RenderConfig {
        surface,
        water_reflection: mirror,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.1);
    let mut renderer = scene.renderer(&config)?;
    let picture = renderer.render_hdr(4).expect("a picture");
    let red = picture.enumerate_pixels().filter(|(x, y, pixel)| {
        let [r, g, b, _] = pixel.0;
        *x > 420 && (144..=170).contains(y) && r > g.max(b) + 0.01
    });
    Some(red.count())
}

// At the side of the picture a ball is wider than in its middle: these two are 1.8 and 3.5 pixels
// wide there, and 2.4 and 4.8 here.
#[test]
fn req_rnd_093_a_ball_at_the_edge_of_the_picture_has_the_width_that_is_seen() {
    for surface in [Surface::Deferred, Surface::Forward] {
        for (mirror, radius, small) in [(MIRROR, 0.8, 0.5), (COARSE, 1.6, 1.)] {
            let red = require_gpu!(red_at_the_edge(surface, mirror, radius));
            let too_small = red_at_the_edge(surface, mirror, small).expect("same GPU");
            println!("{surface:?} {mirror:?}: {red} pixels of {radius} m, {too_small} of {small}");
            assert!(red > 20, "{radius} m are not in the mirror");
            assert_eq!(too_small, 0, "{small} m are in it");
        }
    }
}

/// The draws that water adds to a wide view with parallel rays, with a ball over it.
fn draws_of_water(mirror: WaterReflection, radius: f32, glow: f32) -> Option<u64> {
    let draws = |is_water: bool| {
        let (eye, target) = (Vec3::new(0., 12., 16.), Vec3::ZERO);
        let mut doc = SceneDocument::new("parallel rays");
        let camera = doc.spawn("Camera").position_vec(eye).looking_at(target);
        camera.camera_orthographic(500.).build();
        let mut scene = TestScene { doc, eye, target };
        still_water(&mut scene, 900., is_water);
        let ball = glowing(Vec3::X, glow);
        scene.sphere(Vec3::new(0., 10., -50.), 2. * radius, ball);
        let config = RenderConfig {
            water_reflection: mirror,
            ..Default::default()
        };
        let mut renderer = scene.renderer(&config)?;
        renderer.run(4).expect("frames");
        Some(renderer.frame_counts().draw_calls)
    };
    Some(draws(true)? - draws(false)?)
}

// 0.9 and 1.1 m are both less than a pixel. With parallel rays no thing is near to the eye.
#[test]
fn req_rnd_093_parallel_rays_leave_out_what_is_small_at_any_distance() {
    for mirror in [MIRROR, COARSE] {
        let small = require_gpu!(draws_of_water(mirror, 0.9, 0.));
        let draws = |radius: f32, glow: f32| draws_of_water(mirror, radius, glow);
        println!("{mirror:?}: {small} draws with a small ball");
        assert_eq!(draws(1.1, 0.), Some(small), "less than a pixel");
        assert_eq!(draws(9., 0.), Some(small + 1), "a large ball");
        assert_eq!(draws(0.9, 15.), Some(small + 1), "a small lamp");
    }
}
