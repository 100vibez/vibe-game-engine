//! What the mirror of level water leaves out for its size (REQ-RND-093, criterion 7).

use crate::common::*;
use image::Rgba32FImage;
use std::ops::RangeInclusive;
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

/// A picture of these columns and rows of still water with balls over it: how far to the right
/// each stands, its radius and its colour.
fn over_water(
    (surface, mirror): (Surface, WaterReflection),
    (columns, rows): (u32, u32),
    balls: &[(f32, f32, [f32; 3])],
) -> Option<Rgba32FImage> {
    let mut scene = TestScene::new(Vec3::new(0., 3., 10.), Vec3::new(0., 3., 0.));
    still_water(&mut scene, 300., true);
    for (right, radius, [r, g, b]) in balls {
        let ball = Vec3::new(*right, 5.159_88, -90.);
        scene.sphere(ball, 2. * radius, matte(*r, *g, *b));
    }
    let down = Vec3::new(0.6, -0.1, -1.).normalize();
    scene.sun(DirectionalLight::new(down, Vec3::ONE).with_intensity(20.));
    let mut config = RenderConfig {
        surface,
        water_reflection: mirror,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.1);
    let mut renderer = scene.renderer(&config)?;
    renderer.resize(columns, rows);
    Some(renderer.render_hdr(4).expect("a picture"))
}

/// The pixels of the water in these columns in which one channel is above the others.
fn coloured(picture: &Rgba32FImage, columns: RangeInclusive<u32>, channel: usize) -> usize {
    let of_colour = picture.enumerate_pixels().filter(|(x, y, pixel)| {
        let others = (0..3).filter(|other| *other != channel);
        let most = others.map(|other| pixel[other]).fold(0., f32::max);
        columns.contains(x) && (144..=170).contains(y) && pixel[channel] > most + 0.01
    });
    of_colour.count()
}

/// The red pixels of the water at the right edge of the picture, for a ball of this radius that
/// stands there.
fn red_at_the_edge(surface: Surface, mirror: WaterReflection, radius: f32) -> Option<usize> {
    let ball = (90.212_04, radius, [1., 0., 0.]);
    let picture = over_water((surface, mirror), (WIDTH, HEIGHT), &[ball])?;
    Some(coloured(&picture, 421..=WIDTH - 1, 0))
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

// Half of an odd number of columns or rows is rounded up, so the mirrored picture has another shape
// than the frame. The balls are 2.002 and 4.004 of its columns wide in the first frame, and 1.998
// and 3.996 in the second. By its rows it would be the other way round.
#[test]
fn req_rnd_093_the_width_of_a_thing_counts_the_columns_of_the_mirrored_picture() {
    let frames = [
        ((481, 270), [0.905_640_4, 1.811_058], true),
        ((480, 271), [0.902_368_1, 1.804_515_7], false),
    ];
    for surface in [Surface::Deferred, Surface::Forward] {
        for (size, radii, is_there) in frames {
            for (mirror, radius) in [MIRROR, COARSE].into_iter().zip(radii) {
                let balls = [(0., radius, [1., 0., 0.]), (-20., 2.25, [0., 0., 1.])];
                let picture = require_gpu!(over_water((surface, mirror), size, &balls));
                let red = coloured(&picture, 225..=255, 0);
                let blue = coloured(&picture, 0..=224, 2);
                println!("{surface:?} {mirror:?} {size:?}: {red} red pixels, {blue} blue");
                assert!(blue > 60, "the larger ball is not in the mirror");
                assert_eq!(red > 20, is_there, "{red} pixels of {radius} m");
                assert!(is_there || red == 0, "{red} pixels of {radius} m");
            }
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
