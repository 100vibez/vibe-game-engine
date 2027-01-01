//! REQ-RND-172, criterion 6: a surface whose colour is above white by itself ends at white, without
//! a tint, in the same way in deferred and in forward lighting. Read as linear light before the
//! display curve.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::render::TextureCompression;
use vibe_engine::renderer::{
    DirectionalLight, Material, QualityTier, Reflections, RenderConfig, Smoothing, Surface,
    TextureMapping,
};
use vibe_engine::scene::SceneBuilderExt;

const WAYS: [Surface; 2] = [Surface::Deferred, Surface::Forward];

/// The light in the middle of the face of a cube that fills the picture, and the darkest and the
/// brightest light of its red around there. The sun does not shine into the camera.
fn face(material: Material, surface: Surface) -> Option<(Vec3, [f32; 2])> {
    let mut scene = TestScene::new(Vec3::Z * 5.0, Vec3::ZERO);
    scene.exposed(-1.2_f32.log2());
    let direction = Vec3::new(0.0, -(0.75_f32.sqrt()), -0.5);
    let sun = DirectionalLight::new(direction, Vec3::ONE);
    scene.sun(sun.with_intensity(std::f32::consts::PI));
    scene.cube(Vec3::ZERO, Vec3::splat(6.0), material);
    let mut config = RenderConfig {
        surface,
        smoothing: Smoothing::None,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = scene.renderer_with(&config, TextureCompression::Off)?;
    let picture = renderer.render_hdr(2).expect("a picture");
    let light = |x, y| Vec3::from_slice(&picture.get_pixel(x, y).0);
    let around = (HEIGHT / 4..HEIGHT * 3 / 4)
        .flat_map(|y| (WIDTH / 2 - HEIGHT / 4..WIDTH / 2 + HEIGHT / 4).map(move |x| (x, y)));
    let range = around.fold([f32::MAX, 0.0], |[least, most], (x, y)| {
        let red = light(x, y).x;
        [least.min(red), most.max(red)]
    });
    Some((light(WIDTH / 2, HEIGHT / 2), range))
}

/// A rough surface of this colour.
fn rough(colour: Vec3, alpha: f32, metallic: f32) -> Material {
    Material {
        base_color: colour.extend(alpha),
        metallic,
        roughness: 1.0,
        ..Default::default()
    }
}

/// Checks that a surface whose red is above white looks as one whose red is white.
fn ends_at_white(alpha: f32, metallic: f32, surface: Surface) {
    let drawn = |red| face(rough(Vec3::new(red, 0.3, 0.2), alpha, metallic), surface);
    let (above, _) = require_gpu!(drawn(2.0));
    let (white, _) = require_gpu!(drawn(1.0));
    let what = format!("{surface:?}, alpha {alpha}, metal {metallic}");
    assert!(white.x > 0.1, "{what}: no light");
    assert!(above.abs_diff_eq(white, 0.002), "{what}: {above}, {white}");
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_a_solid_colour_ends_at_white_in_forward_light() {
    ends_at_white(1.0, 0.0, Surface::Forward);
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_a_part_of_a_metal_ends_at_white_in_forward_light() {
    ends_at_white(1.0, 0.25, Surface::Forward);
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_a_whole_metal_ends_at_white_in_forward_light() {
    ends_at_white(1.0, 1.0, Surface::Forward);
}

// REQ-RND-172, criterion 6: a blended surface is lit forward in both ways
#[test]
fn req_rnd_172_a_blended_colour_ends_at_white_in_a_forward_scene() {
    ends_at_white(0.5, 0.0, Surface::Forward);
}

// REQ-RND-172, criterion 6: a blended surface is lit forward in both ways
#[test]
fn req_rnd_172_a_blended_colour_ends_at_white_in_a_deferred_scene() {
    ends_at_white(0.5, 0.0, Surface::Deferred);
}

// REQ-RND-172, criterion 6: the light of lamps takes what a metal reflects from the stored colour,
// which holds no more than white
#[test]
fn req_rnd_172_a_part_of_a_metal_ends_at_white_in_deferred_light() {
    ends_at_white(1.0, 0.25, Surface::Deferred);
}

// REQ-RND-172, criterion 6: the pattern of the ground makes its colour up to 5 % brighter
#[test]
fn req_rnd_172_the_grains_of_a_white_ground_end_at_white() {
    for surface in WAYS {
        let (white, _) = require_gpu!(face(rough(Vec3::ONE, 1.0, 0.0), surface));
        let ground = |tone: f32| {
            let material = Material {
                texture_mapping: TextureMapping::Ground,
                ..rough(Vec3::splat(tone), 1.0, 0.0)
            };
            face(material, surface)
        };
        for tone in [0.98, 1.0] {
            let (_, [least, most]) = require_gpu!(ground(tone));
            assert!(most <= white.x + 0.002, "{surface:?}, {tone}: {most}");
            assert!(least < white.x * 0.97, "{surface:?}, {tone}: no pattern");
        }
        // A darker one keeps its brightest grains.
        let (_, [_, most]) = require_gpu!(ground(0.9));
        let brightest = most / (white.x * 0.9);
        assert!(
            (1.03..1.06).contains(&brightest),
            "{surface:?}: {brightest}"
        );
    }
}

// REQ-RND-172, criterion 6: the brightest grain of the largest colour is still a number, so a black
// picture on it stays black
#[test]
fn req_rnd_172_a_black_picture_on_a_ground_of_the_largest_colour_stays_black() {
    let black = split_texture("rnd172-black", [0, 0, 0, 255], [0, 0, 0, 255]);
    for surface in WAYS {
        for red in [2.0, 3.3e38, f32::MAX] {
            let ground = Material {
                texture_mapping: TextureMapping::Ground,
                base_color_texture: Some(black.clone()),
                ..rough(Vec3::new(red, 0.3, 0.2), 1.0, 0.0)
            };
            let (_, [_, most]) = require_gpu!(face(ground, surface));
            assert!(most < 0.02, "{surface:?}, red {red}: {most}");
        }
    }
}

// REQ-RND-172, criterion 6: a reflection of the screen takes what a metal reflects from a number of
// its own, which is mixed from the colour before that is stored
#[test]
fn req_rnd_172_a_metal_above_white_mirrors_as_a_white_one() {
    // A smooth floor in front of a wall that glows.
    let mirrored = |red: f32| {
        let eye = Vec3::new(0.0, 1.0, 4.0);
        let mut scene = TestScene::new(eye, Vec3::new(0.0, 0.2, 0.0));
        scene.exposed(4.0);
        let floor = Material {
            roughness: 0.1,
            ..rough(Vec3::new(red, 0.3, 0.2), 1.0, 0.25)
        };
        let plane = scene.doc.spawn_plane().scale(20.0, 1.0, 20.0);
        plane.material(floor).build();
        let wall = Vec3::new(20.0, 4.0, 0.1);
        scene.cube(Vec3::new(0.0, 2.0, -2.0), wall, glowing(Vec3::ONE, 4.0));
        let mut config = RenderConfig {
            surface: Surface::Deferred,
            reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
            ..Default::default()
        };
        config.debug.uniform_sky = Some(0.0);
        let mut renderer = scene.renderer_with(&config, TextureCompression::Off)?;
        let picture = renderer.render_hdr(8).expect("a picture");
        // Its mirror ray meets the wall.
        let (x, y) = scene.pixel(Vec3::Z, picture.width(), picture.height());
        Some(picture.get_pixel(x, y).0[0])
    };
    let white = require_gpu!(mirrored(1.0));
    let above = require_gpu!(mirrored(2.0));
    assert!(white > 0.05, "the floor mirrors nothing: {white}");
    assert!((above - white).abs() < 0.01, "{above}, and white {white}");
}
