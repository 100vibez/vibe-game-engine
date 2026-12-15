//! The fog of the scene, lit by the sun and the sky, and the sky seen through it (ADR-0128,
//! REQ-RND-077, REQ-RND-078).

use crate::common::*;
use crate::daylight::{SUN, SUNNY};
use crate::horizon::picture;
use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{CameraExposure, DirectionalLight, Material, Skybox};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// The vertical field of view of the camera, in degrees.
const FOV: f32 = 20.0;
const PI: f32 = std::f32::consts::PI;

/// A scene of the sky of a sunny day, with the sun of `colour` at `elevation` degrees towards
/// +X and `fog`, seen from 2 m above the ground towards `azimuth` degrees from +X (towards
/// -Z at 90) and `pitch` degrees up.
fn fog_scene(
    elevation: f32,
    colour: Vec3,
    fog: &FogSettings,
    (azimuth, pitch): (f32, f32),
) -> SceneDocument {
    let mut doc = SceneDocument::new("fog");
    let (a, p) = (azimuth.to_radians(), pitch.to_radians());
    let eye = Vec3::new(0.0, 2.0, 0.0);
    let view = Vec3::new(a.cos() * p.cos(), p.sin(), -a.sin() * p.cos());
    doc.spawn("Camera")
        .position_vec(eye)
        .looking_at(eye + view * 100.0)
        .camera_perspective(FOV)
        .component("CameraExposure", &CameraExposure::new(SUNNY))
        .build();
    doc.spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    let e = elevation.to_radians();
    let towards = Vec3::new(e.cos(), e.sin(), 0.0);
    let light = DirectionalLight::new(-towards, colour).with_intensity(SUN);
    doc.spawn("Sun")
        .component("DirectionalLight", &light)
        .build();
    doc.spawn("Fog").component("FogSettings", fog).build();
    doc
}

/// The light in the middle of the picture in cd/m², the average of 5 × 5 pixels.
fn middle(light: &Rgba32FImage) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for y in HEIGHT / 2 - 2..=HEIGHT / 2 + 2 {
        for x in WIDTH / 2 - 2..=WIDTH / 2 + 2 {
            let p = light.get_pixel(x, y).0;
            sum += Vec3::new(p[0], p[1], p[2]);
        }
    }
    sum / 25.0 / CameraExposure::new(SUNNY).exposure()
}

/// The phase function of Henyey and Greenstein (1941).
fn phase(g: f32, cos_angle: f32) -> f32 {
    let d = 1.0 + g * g - 2.0 * g * cos_angle;
    (1.0 - g * g) / (4.0 * PI * d * d.sqrt())
}

/// Fog that hides all of the sky in a level view: no falloff, and dense over the 1000 m to
/// the far plane.
fn thick(lit: bool) -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        density: 0.05,
        height_falloff: 0.0,
        lit,
        ..FogSettings::default()
    }
}

/// REQ-RND-077, criteria 1 and 2: the fog towards the sun is brighter than away from it, by
/// the sun's light times the difference of the phase function (the light of the sky is the same
/// both ways), and it has the colour of the sun.
#[test]
fn req_rnd_077_the_fog_towards_the_sun_is_brighter_and_has_its_colour() {
    let (elevation, colour) = (10.0_f32, Vec3::new(1.0, 0.8, 0.6));
    let fog = thick(true);
    let shoot = |azimuth| picture(fog_scene(elevation, colour, &fog, (azimuth, 0.0)));
    let towards = middle(&require_gpu!(shoot(0.0)));
    let away = middle(&require_gpu!(shoot(180.0)));
    println!("towards the sun {towards}, away from it {away}");
    let cos_e = elevation.to_radians().cos();
    let g = fog.anisotropy;
    let expected = colour * SUN * (phase(g, cos_e) - phase(g, -cos_e));
    let measured = towards - away;
    for c in 0..3 {
        let ratio = measured[c] / expected[c];
        assert!(
            (ratio - 1.0).abs() < 0.03,
            "the sun's part of the fog is {measured}, the phase function gives {expected}"
        );
    }
    assert!(luma(towards) > 3.0 * luma(away), "{towards} against {away}");
    let warmth = |c: Vec3| c.x / c.z;
    assert!(
        warmth(towards) > warmth(away) + 0.2,
        "towards the sun the fog has its colour: {towards} against {away}"
    );
}

/// REQ-RND-077, criterion 3: unlit fog keeps its colour as the camera shows it, whatever the
/// lights.
#[test]
fn req_rnd_077_unlit_fog_keeps_its_colour() {
    let fog = FogSettings {
        color: [0.5, 0.25, 0.125],
        ..thick(false)
    };
    let doc = fog_scene(10.0, Vec3::ONE, &fog, (0.0, 0.0));
    let light = require_gpu!(picture(doc));
    let p = light.get_pixel(WIDTH / 2, HEIGHT / 2).0;
    for (c, expected) in fog.color.iter().enumerate() {
        assert!(
            (p[c] / expected - 1.0).abs() < 0.01,
            "the fog is {p:?}, its colour {:?}",
            fog.color
        );
    }
}

/// The relative luminance of each row of the middle column, from the top.
fn column(light: &Rgba32FImage) -> Vec<f32> {
    (0..HEIGHT)
        .map(|y| {
            let p = light.get_pixel(WIDTH / 2, y).0;
            luma(Vec3::new(p[0], p[1], p[2]))
        })
        .collect()
}

/// The new scene's floor of 2 km, seen level from 2 m above it, with `fog`.
fn horizon(fog: &FogSettings) -> SceneDocument {
    let mut doc = fog_scene(45.0, Vec3::new(1.0, 0.95, 0.88), fog, (90.0, 0.0));
    let floor = Material {
        roughness: 1.0,
        ..matte(0.5, 0.5, 0.5)
    };
    doc.spawn_plane()
        .scale(2000.0, 1.0, 2000.0)
        .material(floor)
        .build();
    doc
}

/// REQ-RND-078, criteria 1 and 2: along a column through the horizon, the fogged floor meets
/// the fogged sky without a step, and the fog thins upwards into the sky. The rows of the
/// steps are those from 20 above the middle (the horizon) to 20 below it.
#[test]
fn req_rnd_078_the_fogged_floor_meets_the_sky_without_a_step() {
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        ..FogSettings::default()
    };
    let foggy = column(&require_gpu!(picture(horizon(&fog))));
    let clear = column(&require_gpu!(picture(horizon(&FogSettings::default()))));
    let row = HEIGHT / 2;
    // From 1.5 degrees above the horizon to 1.5 below it: 20 rows.
    let near = (row - 20) as usize..(row + 20) as usize;
    let steps: Vec<f32> = near
        .clone()
        .map(|y| (foggy[y + 1] / foggy[y] - 1.0).abs())
        .collect();
    let largest = steps.iter().copied().fold(0.0, f32::max);
    let clear_largest = near
        .map(|y| (clear[y + 1] / clear[y] - 1.0).abs())
        .fold(0.0, f32::max);
    println!("largest step between rows: {largest} with fog, {clear_largest} without");
    // Below the horizon the floor comes out of the fog quickly but smoothly, by up to 2.3 %
    // a row; without fog it meets the sky with a step of more than 100 %.
    assert!(largest < 0.03, "a step near the horizon: {steps:?}");
    // The steps between the rows within 2 of the horizon, which lies between rows 19 and 20.
    let at_horizon = steps[17..22].iter().copied().fold(0.0, f32::max);
    assert!(at_horizon < 0.005, "a step at the horizon: {steps:?}");
    // The sky is fogged: at the horizon it is the fog's light, high up nearly the sky's.
    let (top, at) = (0, row as usize - 2);
    let fogged = |y: usize| (foggy[y] / clear[y] - 1.0).abs();
    assert!(fogged(at) > 0.05, "the sky at the horizon is not fogged");
    assert!(fogged(top) < fogged(at), "the fog does not thin upwards");
}
