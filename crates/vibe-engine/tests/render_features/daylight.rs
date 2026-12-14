//! A sunny day: the light of the sun in lux, the sky that goes with it, and the exposure of
//! the camera in EV100 (REQ-RND-047, REQ-RND-048, ADR-0040).
//!
//! The limits come from the clear-sky model of the European Solar Radiation Atlas
//! (Rigollier et al. 2000), as the annex to CIBSE Guide A (2015) tabulates it: with the sun
//! at 60 degrees and a Linke turbidity from 2.5 to 4.5, the sky gives a horizontal surface
//! 0.10 to 0.25 of the irradiance that the sun gives it (table 8, figure 8). The light of the
//! sky has 1.1 times as many lumens per watt as that of the sun (Kinghorn and Muneer, in the
//! same annex), so in illuminance the part is 0.11 to 0.28.

use std::path::PathBuf;

use crate::common::*;
use image::{Rgba32FImage, RgbaImage};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    CameraExposure, DirectionalLight, Material, PointLight, RenderConfig, Skybox,
};
use vibe_engine::scene::{ComponentData, SceneBuilderExt, SceneDocument};

/// The illuminance of a clear-day sun on a surface that faces it, in lux.
pub(crate) const SUN: f32 = 100_000.0;
/// The exposure of a sunny day.
pub(crate) const SUNNY: f32 = 15.0;
/// The part of the illuminance of the sun on a horizontal surface that the sky adds, with
/// the sun at 60 degrees: from a Linke turbidity of 2.5 to one of 4.5.
pub(crate) const SKY_PART: [f32; 2] = [0.11, 0.28];

/// A scene that the camera sees with the exposure of a sunny day.
pub(crate) fn sunny_scene(eye: Vec3, target: Vec3) -> TestScene {
    exposed_scene(eye, target, SUNNY)
}

/// A scene with a sky without a picture, seen with the exposure `ev100`.
fn exposed_scene(eye: Vec3, target: Vec3, ev100: f32) -> TestScene {
    let mut doc = SceneDocument::new("sunny day");
    doc.spawn("Camera")
        .position_vec(eye)
        .looking_at(target)
        .camera_perspective(60.0)
        .component("CameraExposure", &CameraExposure::new(ev100))
        .build();
    doc.spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    TestScene { doc, eye, target }
}

/// A sun of [`SUN`] lux that shines from `towards`, with shadows.
pub(crate) fn sun(towards: Vec3, color: Vec3) -> DirectionalLight {
    DirectionalLight::new(-towards, color)
        .with_intensity(SUN)
        .with_shadows(true)
}

pub(crate) fn config() -> RenderConfig {
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    config
}

/// The luminance of a pixel of a picture of the light, in cd/m², from the light that the
/// picture holds with the exposure of a sunny day: the average of a block of 5 by 5.
pub(crate) fn luminance(light: &Rgba32FImage, (x, y): (u32, u32)) -> f32 {
    let mut sum = 0.0;
    for py in y - 2..=y + 2 {
        for px in x - 2..=x + 2 {
            let p = light.get_pixel(px, py).0;
            sum += luma(Vec3::new(p[0], p[1], p[2]));
        }
    }
    sum / 25.0 / CameraExposure::new(SUNNY).exposure()
}

/// The elevation of the sun of the tests of the floor, for which the limits are given.
pub(crate) const ELEVATION_DEGREES: f32 = 60.0;
/// The albedo of the floor.
pub(crate) const ALBEDO: f32 = 0.5;

/// A floor of [`ALBEDO`] under a sun of [`SUN`] lux at [`ELEVATION_DEGREES`], with a wall
/// that throws its shadow towards -x, and the sky `sky`.
pub(crate) fn floor_under(sky: &Skybox) -> TestScene {
    let mut scene = sunny_scene(Vec3::new(0.0, 8.0, 14.0), Vec3::ZERO);
    let sky = ComponentData::from_value(sky).expect("a sky is data");
    let entity = scene.doc.entities.iter_mut().find(|e| e.name == "Sky");
    let entity = entity.expect("the scene has its sky");
    entity.components.insert("Skybox".to_string(), sky);
    let elevation = ELEVATION_DEGREES.to_radians();
    let towards = Vec3::new(elevation.cos(), elevation.sin(), 0.0);
    scene.sun(sun(towards, Vec3::ONE));
    let floor = Material {
        roughness: 1.0,
        ..matte(ALBEDO, ALBEDO, ALBEDO)
    };
    let plane = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    plane.material(floor).build();
    let wall = (Vec3::new(0.0, 2.0, 0.0), Vec3::new(1.0, 4.0, 6.0));
    scene.cube(wall.0, wall.1, matte(0.5, 0.5, 0.5));
    scene
}

/// The luminance of the floor of [`floor_under`] in the sun and in the shadow of the wall.
pub(crate) fn lit_and_shaded(scene: &TestScene) -> Option<(f32, f32)> {
    let mut renderer = scene.renderer(&config())?;
    let light = renderer.render_hdr(2).expect("a frame should render");
    let at = |world| scene.pixel(world, WIDTH, HEIGHT);
    let lit = luminance(&light, at(Vec3::new(4.0, 0.0, 2.0)));
    let shaded = luminance(&light, at(Vec3::new(-1.6, 0.0, 1.0)));
    Some((lit, shaded))
}

/// Fails unless the sky adds to the floor the part of the light of the sun that a clear sky
/// adds, [`SKY_PART`].
pub(crate) fn assert_clear_sky_part(lit: f32, shaded: f32) {
    let part = shaded / (lit - shaded);
    assert!(
        (SKY_PART[0]..=SKY_PART[1]).contains(&part),
        "the sky adds {part} of the light of the sun, {SKY_PART:?} are expected"
    );
}

/// REQ-RND-047 and REQ-RND-048: a sun of 100,000 lux at 60 degrees gives a grey floor the
/// luminance that its illuminance gives, and the sky adds the part that a clear sky adds.
#[test]
fn req_rnd_048_the_sky_adds_to_the_sun_what_a_clear_sky_adds() {
    let scene = floor_under(&Skybox::procedural());
    let (lit, shaded) = require_gpu!(lit_and_shaded(&scene));
    // A matt surface of albedo a under an illuminance E has the luminance a E / pi.
    let from_sun = (lit - shaded) * std::f32::consts::PI / ALBEDO;
    let expected = SUN * ELEVATION_DEGREES.to_radians().sin();
    assert!(
        (from_sun / expected - 1.0).abs() < 0.1,
        "the sun gives {from_sun} lux on the floor, and {expected} are expected"
    );
    assert_clear_sky_part(lit, shaded);
}

/// A floor and a wall under a sun, with a lamp and a glowing cube, all `brightness` times
/// as bright as on a sunny day, seen with an exposure that is as many stops higher.
fn brighter_by(brightness: f32) -> TestScene {
    let eye = Vec3::new(0.0, 6.0, 10.0);
    let mut scene = exposed_scene(eye, Vec3::ZERO, SUNNY + brightness.log2());
    let towards = Vec3::new(0.5, 0.8, 0.3).normalize();
    scene.sun(sun(towards, Vec3::ONE).with_intensity(SUN * brightness));
    scene
        .doc
        .spawn_plane()
        .scale(40.0, 1.0, 40.0)
        .material(matte(0.5, 0.5, 0.5))
        .build();
    scene.cube(
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::splat(2.0),
        matte(0.6, 0.3, 0.2),
    );
    // A glow of 20,000 cd/m², about as bright as the floor in the sun.
    let glow = glowing(Vec3::new(0.2, 0.6, 1.0), 20_000.0 * brightness);
    scene.cube(Vec3::new(3.0, 0.5, 1.0), Vec3::ONE, glow);
    let lamp = PointLight::new(Vec3::new(1.0, 0.8, 0.6), 8.0).with_intensity(50_000.0 * brightness);
    scene
        .doc
        .spawn("Lamp")
        .position_vec(Vec3::new(-3.0, 1.0, 2.0))
        .component("PointLight", &lamp)
        .build();
    scene
}

/// REQ-RND-047: the exposure of the camera applies to all light. A scene with ten times the
/// light everywhere, seen with an exposure 3.3 stops higher, gives the same picture.
#[test]
fn req_rnd_047_the_exposure_of_the_camera_scales_all_light() {
    let picture = |brightness| {
        let scene = brighter_by(brightness);
        let mut renderer = scene.renderer(&config())?;
        Some(renderer.render_hdr(2).expect("a frame should render"))
    };
    let (sunny, brighter) = (require_gpu!(picture(1.0)), require_gpu!(picture(10.0)));
    let mut largest = 0.0_f32;
    let mut total = 0.0_f32;
    for (a, b) in sunny.pixels().zip(brighter.pixels()) {
        for c in 0..3 {
            let difference = (a.0[c] - b.0[c]).abs() / a.0[c].max(b.0[c]).max(0.01);
            largest = largest.max(difference);
            total += a.0[c];
        }
    }
    assert!(total > 0.0, "the picture is not black");
    assert!(
        largest < 0.02,
        "the pictures differ by up to {largest} of their light"
    );
}

/// A courtyard of grey walls, as the demo has one, on a sunny day.
fn courtyard() -> TestScene {
    let eye = Vec3::new(1.5, 1.62, 3.0);
    let mut scene = sunny_scene(eye, Vec3::new(-1.0, 1.2, -8.0));
    let towards = -Vec3::new(-0.4, -1.0, -0.3).normalize();
    scene.sun(sun(towards, Vec3::new(1.0, 0.95, 0.88)));
    let grey = |value: f32| matte(value, value, value);
    let boxes = [
        ((0.0, -0.5, -9.0), (17.0, 1.0, 31.0), grey(0.5)),
        ((0.0, 2.0, 6.25), (17.0, 4.0, 0.5), grey(0.55)),
        ((-8.25, 2.0, -5.0), (0.5, 4.0, 22.0), grey(0.55)),
        ((8.25, 2.0, -5.0), (0.5, 4.0, 22.0), grey(0.55)),
        ((-4.75, 2.0, -16.25), (6.5, 4.0, 0.5), grey(0.55)),
        ((4.75, 2.0, -16.25), (6.5, 4.0, 0.5), grey(0.55)),
        ((-5.0, 0.35, -6.0), (5.0, 0.7, 4.0), grey(0.65)),
        ((0.0, 1.5, -16.25), (3.0, 3.0, 0.5), grey(0.4)),
        ((-6.2, 1.0, -6.0), (0.6, 0.6, 0.6), grey(0.7)),
        ((3.0, 0.05, -11.0), (2.0, 0.1, 2.0), matte(0.8, 0.45, 0.15)),
    ];
    for ((x, y, z), (w, h, d), material) in boxes {
        scene.cube(Vec3::new(x, y, z), Vec3::new(w, h, d), material);
    }
    scene
}

/// REQ-RND-048: in the courtyard, the floor in the sun is several times as bright as the
/// floor in the shadow of a wall, the face of a box towards the sun is brighter than its
/// face away from it, and the sky is not the brightest part of the picture.
#[test]
fn req_rnd_048_the_courtyard_is_lit_by_its_sun() {
    let scene = courtyard();
    let mut renderer = require_gpu!(scene.renderer(&config()));
    let light = renderer.render_hdr(2).expect("a frame should render");
    let at = |world| scene.pixel(world, WIDTH, HEIGHT);
    let lit_floor = luminance(&light, at(Vec3::new(0.0, 0.0, -2.0)));
    let shaded_floor = luminance(&light, at(Vec3::new(7.2, 0.0, -8.0)));
    // In the open, the shadow has the light of the sky only: at most 0.28 of that of the
    // sun. Next to the wall, at least half of the sky is open: at least 0.055.
    let ratio = lit_floor / shaded_floor;
    let limits = [1.0 + 1.0 / SKY_PART[1], 1.0 + 1.0 / (0.5 * SKY_PART[0])];
    assert!(
        (limits[0]..=limits[1]).contains(&ratio),
        "the floor in the sun is {ratio} times as bright as in the shadow, {limits:?} expected"
    );
    // The top of the ledge faces the sun more than the front of the ledge.
    let top = luminance(&light, at(Vec3::new(-3.5, 0.7, -5.0)));
    let front = luminance(&light, at(Vec3::new(-3.5, 0.35, -4.0)));
    assert!(top > 1.5 * front, "top {top}, front {front}");
    let sky = luminance(&light, (WIDTH / 2, 10));
    assert!(lit_floor > sky, "floor in the sun {lit_floor}, sky {sky}");
    compare_with_stored(
        &renderer.render(1).expect("a frame should render"),
        "courtyard",
    );
}

/// Compares a picture with the one stored for the test, or stores it when
/// `VIBE_STORE_PICTURES` is set. GPUs round differently, so a picture passes when at most
/// 1% of its pixels differ by more than 24 of 255 in a channel.
fn compare_with_stored(picture: &RgbaImage, name: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/render_features/pictures")
        .join(format!("{name}.png"));
    if std::env::var_os("VIBE_STORE_PICTURES").is_some() {
        picture.save(&path).expect("the picture is stored");
        return;
    }
    let stored = image::open(&path)
        .expect("a stored picture; VIBE_STORE_PICTURES=1 stores one")
        .to_rgba8();
    assert_eq!(stored.dimensions(), picture.dimensions());
    let differing = stored
        .pixels()
        .zip(picture.pixels())
        .filter(|(a, b)| (0..3).any(|c| a.0[c].abs_diff(b.0[c]) > 24))
        .count();
    let total = (picture.width() * picture.height()) as usize;
    assert!(
        differing * 100 <= total,
        "{differing} of {total} pixels differ from {}",
        path.display()
    );
}
