//! Bloom looks for lamps only at the sides of the picture that have one. That must not show.

use super::*;
use image::RgbaImage;
use vibe_engine::prelude::Transform;

/// Lines of the picture, and the pixels of its border.
const LINES: u32 = 270;
const BORDER: f32 = 16.0;

/// Pixels right of and below the middle of the picture, at the distance of the lamp, in metres.
fn place(right: f32, down: f32) -> Vec3 {
    Vec3::new(right, -down, 0.0) / focal() * DISTANCE + Vec3::NEG_Z * DISTANCE
}

/// Pixels between the middle of the picture and a place at an angle of 45 degrees.
fn focal() -> f32 {
    Way {
        lines: LINES,
        ..WAY
    }
    .focal()
}

/// Half the picture, in pixels.
fn half() -> (f32, f32) {
    (LINES as f32 * 8.0 / 9.0, LINES as f32 / 2.0)
}

/// A lamp that is `outside` pixels past the edge in the direction of `way`, each part -1, 0 or 1.
fn past((right, down): (f32, f32), outside: f32) -> Vec3 {
    let (width, height) = half();
    place(right * (width + outside), down * (height + outside))
}

/// The lamp, and at every side a ball behind a wall, all outside the picture. When the balls glow,
/// bloom looks for lamps at all four sides, and finds nothing more, as the walls hide them.
fn renderer(everywhere: bool, smoothing: Smoothing) -> Option<HeadlessRenderer> {
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let metre = DISTANCE / focal();
    let (width, height) = half();
    for (right, down) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        // Beside the middle of a side, where the lamp does not come.
        let along = Vec3::new(down, right, 0.0) * 120.0 * metre;
        let out = BORDER / 2.0;
        let behind = place(right * (width + out), down * (height + out)) + along;
        let ball = if everywhere {
            glowing(Vec3::ONE, LIGHT)
        } else {
            matte(0.0, 0.0, 0.0)
        };
        scene.sphere(behind, 4.0 * metre, ball);
        let wall = Vec3::splat(24.0 * metre);
        scene.cube(behind * 0.95, wall, matte(0.0, 0.0, 0.0));
    }
    let lamp = scene.doc.spawn_sphere().position_vec(past((0.0, 0.0), 0.0));
    let lamp = lamp.uniform_scale(6.0 * metre);
    let _ = lamp.material(glowing(Vec3::ONE, LIGHT)).build();
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = Tonemapping::None;
    config.bloom = Bloom::Glow(only_glow());
    config.output.exposure = -3.0;
    config.smoothing = smoothing;
    gpu_driver::open(|| {
        HeadlessRenderer::new(scene.doc.clone(), config.clone(), LINES * 16 / 9, LINES)
    })
}

/// Moves the lamp, which is the only ball of its size.
fn put(renderer: &mut HeadlessRenderer, at: Vec3) {
    let size = 6.0 * DISTANCE / focal();
    let mut all = renderer.world_mut().query::<&mut Transform>();
    for mut transform in all.iter_mut(renderer.world_mut()) {
        if (transform.scale.x - size).abs() < 1e-4 {
            transform.position = at;
        }
    }
}

/// The picture of each frame while the lamp comes in from far outside, crosses the edge and goes
/// back out.
fn film(renderer: &mut HeadlessRenderer, way: (f32, f32)) -> Vec<RgbaImage> {
    // From outside the border to where nothing of the lamp comes from beside the picture any more.
    let far = 1.5 * BORDER;
    let places = (0..=24).map(|i| far - i as f32 * 2.0);
    let places: Vec<f32> = places.clone().chain(places.rev()).collect();
    put(renderer, past(way, far));
    renderer.run(16).expect("frames should render");
    let picture = |outside: &f32| {
        put(renderer, past(way, *outside));
        renderer.render(1).expect("frame should render")
    };
    places.iter().map(picture).collect()
}

// REQ-RND-106, criteria 1, 2 and 5
#[test]
fn req_rnd_106_a_lamp_that_comes_to_a_side_without_one_shows_no_switch() {
    for smoothing in [Smoothing::Temporal, Smoothing::None] {
        let mut some = require_gpu!(renderer(false, smoothing.clone()));
        let mut all = renderer(true, smoothing.clone()).expect("a GPU");
        // Each side, and two corners, where the lamp comes to two sides in the same frame.
        for way in [
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
        ] {
            let (some, all) = (film(&mut some, way), film(&mut all, way));
            let light = |picture: &RgbaImage| -> u64 {
                picture.pixels().map(|pixel| u64::from(pixel.0[1])).sum()
            };
            assert_eq!(light(&some[0]), 0, "{way:?}: nothing glows at first");
            let most = some.iter().map(light).max();
            assert!(most > Some(10_000), "{way:?}: the lamp glows: {most:?}");
            for (frame, (some, all)) in some.iter().zip(&all).enumerate() {
                assert!(
                    some.as_raw() == all.as_raw(),
                    "{smoothing:?}, {way:?}: frame {frame} differs"
                );
            }
        }
    }
}
