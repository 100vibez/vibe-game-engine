//! The shadows of the sun seen from high above the floor of a new scene of the editor: they
//! reach over what the view shows, at full strength, and the open floor does not shadow
//! itself in the large cascades (REQ-RND-072).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{DirectionalLight, RenderConfig};

use crate::common::*;
use crate::probe_grid::SUN_DIRECTION;

/// Boxes 3 m wide on the floor: the one of issue #872, 4 m high, and others up to 45 m from
/// the middle, 6 m high. Each lies on the side of the middle from which its shadow falls
/// towards the middle, so that seen from above the box does not hide its shadow.
const BOXES: [(Vec3, f32); 7] = [
    (Vec3::new(10.0, 0.0, -10.0), 4.0),
    (Vec3::new(35.0, 0.0, 12.0), 6.0),
    (Vec3::new(45.0, 0.0, -8.0), 6.0),
    (Vec3::new(28.0, 0.0, -25.0), 6.0),
    (Vec3::new(0.0, 0.0, -28.0), 6.0),
    (Vec3::new(30.0, 0.0, 25.0), 6.0),
    (Vec3::new(-15.0, 0.0, -28.0), 6.0),
];

/// Which light the sun gives.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sun {
    Shadows,
    NoShadows,
    Off,
}

/// The floor of a new scene of the editor, a slab of 2000 × 0.1 × 2000 m with its top at 0,
/// with the boxes, under the sun of a new scene, seen from `eye`.
fn floor_with_boxes(eye: Vec3, target: Vec3, sun: Sun) -> TestScene {
    let mut scene = TestScene::new(eye, target);
    let intensity = if sun == Sun::Off { 0.0 } else { 2.0 };
    let light = DirectionalLight::new(SUN_DIRECTION, Vec3::ONE).with_intensity(intensity);
    scene.sun(light.with_shadows(sun == Sun::Shadows));
    let floor = Vec3::new(2000.0, 0.1, 2000.0);
    scene.cube(Vec3::new(0.0, -0.05, 0.0), floor, matte(0.5, 0.5, 0.5));
    for (place, height) in BOXES {
        let size = Vec3::new(3.0, height, 3.0);
        scene.cube(place + Vec3::Y * height / 2.0, size, matte(0.6, 0.6, 0.6));
    }
    scene
}

/// A place on the floor in the shadow of a box, beside it: where the shadow of its middle
/// 1 m below its top falls.
fn in_the_shadow((place, height): (Vec3, f32)) -> Vec3 {
    let along = Vec3::new(SUN_DIRECTION.x, 0.0, SUN_DIRECTION.z);
    place + along * ((height - 1.0) / -SUN_DIRECTION.y)
}

fn shoot(view: &str, (eye, target): (Vec3, Vec3), sun: Sun) -> Option<Shot> {
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    let name = format!("sun_shadow_reach_{view}_{sun:?}");
    floor_with_boxes(eye, target, sun).shoot(&name, &config, 3)
}

// REQ-RND-072, criterion 2
#[test]
fn req_rnd_072_every_box_has_its_whole_shadow_seen_from_60_m() {
    let view = (Vec3::new(0.0, 60.0, 0.0), Vec3::new(0.0, 0.0, -0.01));
    let lit = require_gpu!(shoot("down", view, Sun::NoShadows));
    let shadowed = shoot("down", view, Sun::Shadows).expect("there is a GPU");
    let dark = shoot("down", view, Sun::Off).expect("there is a GPU");
    for shadow in BOXES.map(in_the_shadow) {
        // How much of the sun the shadow takes away: 1 where it takes all of it.
        let (lit, shadowed, dark) = (lit.luma(shadow), shadowed.luma(shadow), dark.luma(shadow));
        let strength = (lit - shadowed) / (lit - dark);
        assert!(
            strength > 0.95,
            "the shadow at {shadow} takes {strength:.3} of the sun: {shadowed:.3} in it, \
             {lit:.3} without shadows, {dark:.3} without the sun"
        );
    }
}

// REQ-RND-072, criterion 5
#[test]
fn req_rnd_072_the_open_floor_does_not_shadow_itself_far_away() {
    // A view at a slant from 60 m up, whose upper quarter shows open floor 150 m to 350 m
    // away, in the largest cascades.
    let view = (Vec3::new(40.0, 60.0, 60.0), Vec3::ZERO);
    let lit = require_gpu!(shoot("slant", view, Sun::NoShadows));
    let shadowed = shoot("slant", view, Sun::Shadows).expect("there is a GPU");
    let rows = HEIGHT / 4;
    let (mut darker, mut largest) = (0u64, 0u8);
    for y in 0..rows {
        for x in 0..WIDTH {
            let [a, b] = [&lit, &shadowed].map(|shot| shot.image.get_pixel(x, y).0[1]);
            darker += u64::from(a.saturating_sub(b));
            largest = largest.max(a.abs_diff(b));
        }
    }
    let mean = darker as f64 / f64::from(rows * WIDTH);
    assert!(
        mean < 0.05 && largest <= 2,
        "the open floor is darker with shadows by {mean:.3} of 255 on average, {largest} at most"
    );
}
