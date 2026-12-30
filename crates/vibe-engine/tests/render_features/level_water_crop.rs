//! No mirrored thing is lost where the mirrored view is cut to the water (issue #1728, REQ-RND-093).
//!
//! In each scene a small thing glows or does not, and the light of the water has to tell.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{LevelWater, Material, RenderConfig, Surface};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// Red light that is far brighter than all else.
const GLOW: f32 = 100.;

/// Water without a colour of its own.
fn water(scene: &mut TestScene, (z, scale): (f32, Vec3), roughness: f32, ripples: f32) {
    let sheet = scene.doc.spawn_plane().position(0., 0., z);
    let sheet = sheet.scale(scale.x, scale.y, scale.z).material(Material {
        roughness,
        ..matte(0., 0., 0.)
    });
    sheet
        .component("LevelWater", &LevelWater { ripples })
        .build();
}

/// How much redder each pixel gets when the thing in the scene glows.
fn glow(scene: impl Fn(f32) -> TestScene, surface: Surface) -> Option<Vec<(u32, u32, f32)>> {
    let mut config = RenderConfig {
        surface,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.);
    let picture = |intensity: f32| {
        let mut renderer = scene(intensity).renderer(&config)?;
        Some(renderer.render_hdr(4).expect("a picture"))
    };
    let (dark, bright) = (picture(0.)?, picture(GLOW)?);
    let pixels = bright.enumerate_pixels().zip(dark.pixels());
    let redder = pixels.map(|((x, y, b), a)| (x, y, b.0[0] - a.0[0]));
    Some(redder.collect())
}

/// A small cube far behind a sheet of this length, which is mirrored in its last row of pixels.
fn cube_at_the_edge(length: f32, intensity: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 2., 6.), Vec3::new(0., 2., 0.));
    let place = (-7.874_193, Vec3::new(8., 1., length));
    water(&mut scene, place, 0.04, 0.);
    let cube = Vec3::new(0.135_998, 1.535_95, -24.);
    scene.cube(cube, Vec3::splat(0.04), glowing(Vec3::X, intensity));
    scene
}

// The mirrored picture has half the size of the frame, so the filter between its pixels reaches two
// pixels of the frame beside the water.
#[test]
fn req_rnd_093_the_last_pixel_of_the_water_mirrors_what_the_filter_reaches() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let red = |length: f32| {
            let pixels = glow(|intensity| cube_at_the_edge(length, intensity), surface)?;
            let is_it = |pixel: &&(u32, u32, f32)| (pixel.0, pixel.1) == (240, 164);
            Some(pixels.iter().find(is_it).expect("in the picture").2)
        };
        let short = require_gpu!(red(4.));
        let long = red(4.6).expect("same GPU");
        println!("{surface:?}: {short} at the edge of the water, {long} within longer water");
        assert!(long > 1., "nothing is mirrored there");
        assert!((short - long).abs() < 0.02 * long, "{short} for {long}");
    }
}

/// A cube high over a small pond, seen with parallel rays.
fn cube_over_a_pond(ripples: f32, intensity: f32) -> TestScene {
    let (eye, target) = (Vec3::new(0., 12., 16.), Vec3::ZERO);
    let mut doc = SceneDocument::new("parallel rays");
    let camera = doc.spawn("Camera").position_vec(eye).looking_at(target);
    camera.camera_orthographic(20.).build();
    let mut scene = TestScene { doc, eye, target };
    water(&mut scene, (0., Vec3::ONE), 0.1, ripples);
    let behind = Vec3::new(0., 60., -80.);
    scene.cube(behind, Vec3::new(20., 20., 0.2), matte(0., 0., 0.));
    let cube = Vec3::new(-1.82, 53.7, -75.);
    scene.cube(cube, Vec3::ONE, glowing(Vec3::X, intensity));
    scene
}

// A ripple turns a parallel ray by an angle, so the lookup moves by more the farther the thing is.
#[test]
fn req_rnd_093_ripples_mirror_a_far_thing_with_parallel_rays() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let red = |ripples: f32| {
            let pixels = glow(|intensity| cube_over_a_pond(ripples, intensity), surface)?;
            Some(pixels.iter().filter(|pixel| pixel.2 > 0.01).count())
        };
        let (rippled, flat) = (require_gpu!(red(2.)), red(0.).expect("same GPU"));
        println!("{surface:?}: {rippled} pixels with ripples, {flat} without");
        assert!(rippled > 50, "{rippled} pixels mirror the cube");
        assert_eq!(flat, 0, "the cube stands over the pond itself");
    }
}

/// A cube high over a narrow strip of rippled water, seen through a very wide lens.
fn cube_through_a_wide_lens(length: f32, ripples: f32, intensity: f32) -> TestScene {
    let (eye, target) = (Vec3::new(0., 10., 19.9), Vec3::new(0., 10., 0.));
    let mut doc = SceneDocument::new("a wide lens");
    let camera = doc.spawn("Camera").position_vec(eye).looking_at(target);
    camera.camera_perspective(164.).build();
    let mut scene = TestScene { doc, eye, target };
    water(
        &mut scene,
        (18.198_385, Vec3::new(1.5, 1., length)),
        0.04,
        ripples,
    );
    let cube = Vec3::new(-0.558_688_3, 40.281_95, 9.9);
    scene.cube(
        cube,
        Vec3::new(0.35, 0.35, 0.02),
        glowing(Vec3::X, intensity),
    );
    scene
}

// In the corner of such a picture the ray and the turn of a ripple are a right angle together.
#[test]
fn req_rnd_093_ripples_mirror_through_a_very_wide_lens() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let red = |length: f32, ripples: f32| {
            let scene = |intensity| cube_through_a_wide_lens(length, ripples, intensity);
            let pixels = glow(scene, surface)?;
            let is_it = |pixel: &&(u32, u32, f32)| (pixel.0, pixel.1) == (240, 246);
            Some(pixels.iter().find(is_it).expect("in the picture").2)
        };
        let short = require_gpu!(red(0.04, 2.));
        let long = red(1.2, 2.).expect("same GPU");
        let flat = red(0.04, 0.).expect("same GPU");
        println!("{surface:?}: {short} in the strip, {long} within longer water, {flat} flat");
        assert!(long > 1., "nothing is mirrored there");
        assert_eq!(flat, 0., "only a ripple turns the ray to the cube");
        assert!((short - long).abs() < 0.02 * long, "{short} for {long}");
    }
}
