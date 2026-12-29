//! The distance from the camera that the fog leaves clear (REQ-RND-151).
//!
//! A grey wall fills the view of a camera at the origin, so every pixel is as far as the wall
//! or a little farther. A lamp hangs between the camera and the wall.

use crate::common::*;
use image::Rgba32FImage;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{LevelWater, LitAir, Mesh, PointLight, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

const DENSITY: f32 = 0.05;
/// The light of the unlit fog, as the camera shows it.
const FOG: [f32; 3] = [0.5, 0.25, 0.125];
/// The distance that stays clear. The corners of the near wall are 31 m away.
const CLEAR: f32 = 40.0;
const NEAR: f32 = 20.0;
const FAR: f32 = 60.0;

fn fog(mode: FogMode, clear_distance: f32) -> FogSettings {
    FogSettings {
        enabled: true,
        mode,
        color: FOG,
        density: DENSITY,
        height_falloff: 0.0,
        lit: false,
        clear_distance,
        ..FogSettings::default()
    }
}

/// The picture of the wall `distance` metres from a camera at `height`, in `fog` if any.
fn wall(distance: f32, height: f32, fog: Option<FogSettings>, air: LitAir) -> Option<Rgba32FImage> {
    let eye = Vec3::new(0.0, height, 0.0);
    let scene = TestScene::new(eye, eye + Vec3::NEG_Z);
    let config = RenderConfig {
        lit_air: air,
        ..RenderConfig::default()
    };
    let mut renderer = scene.renderer(&config)?;
    let world = renderer.world_mut();
    let place = Transform::from_position(eye + Vec3::new(0.0, 0.0, -distance - 0.5));
    let size = Vec3::new(400.0, 400.0, 1.0);
    world.spawn((place.with_scale(size), Mesh::cube(), matte(0.5, 0.5, 0.5)));
    let lamp = PointLight::new(Vec3::ONE, 30.0)
        .with_intensity(2000.0)
        .with_shadows(false);
    let beside = eye + Vec3::new(3.0, 2.0, -10.0);
    world.spawn((Transform::from_position(beside), lamp));
    if let Some(fog) = fog {
        world.spawn((fog,));
    }
    Some(renderer.render_hdr(1).expect("a frame should render"))
}

/// The largest difference between two pictures of one size, in red, green or blue of any
/// pixel. Each of them is a number: a channel that is none would count as no difference.
pub(crate) fn largest(a: &Rgba32FImage, b: &Rgba32FImage) -> f32 {
    let (size, other) = (a.dimensions(), b.dimensions());
    assert_eq!(size, other, "the pictures have one size");
    let pairs = a.pixels().zip(b.pixels());
    pairs.fold(0.0, |most, (a, b)| {
        (0..3).fold(most, |most, c| {
            let (a, b) = (a.0[c], b.0[c]);
            assert!(a.is_finite() && b.is_finite(), "{a} or {b} is no number");
            most.max((a - b).abs())
        })
    })
}

pub(crate) fn middle(light: &Rgba32FImage) -> Vec3 {
    let p = light.get_pixel(WIDTH / 2, HEIGHT / 2).0;
    Vec3::new(p[0], p[1], p[2])
}

/// The light of the wall in the middle with `seen` of it coming through the unlit fog.
fn through(wall: Vec3, seen: f32) -> Vec3 {
    wall * seen + Vec3::from(FOG) * (1.0 - seen)
}

/// A light is within 1 % of the expected one in each colour. The expected light is above
/// nothing and both are numbers: two lights below nothing would be near each other, too.
pub(crate) fn assert_near(measured: Vec3, expected: Vec3, what: &str) {
    println!("{what}: {measured}, expected {expected}");
    for c in 0..3 {
        assert!(
            measured[c].is_finite() && expected[c].is_finite() && expected[c] > 0.0,
            "{what}: {measured} and {expected} are no light to compare"
        );
        let ratio = measured[c] / expected[c];
        assert!(
            (ratio - 1.0).abs() < 0.01,
            "{what}: {measured}, expected {expected}"
        );
    }
}

/// Criterion 1: what is nearer than the clear distance keeps its light exactly, in both
/// exponential modes, also with lit fog and its lamps and shadows in the air.
#[test]
fn req_rnd_151_what_is_nearer_than_the_clear_distance_keeps_its_light() {
    let plain = require_gpu!(wall(NEAR, 0.0, None, LitAir::None));
    let fogged = require_gpu!(wall(
        NEAR,
        0.0,
        Some(fog(FogMode::Exponential, 0.0)),
        LitAir::None
    ));
    println!(
        "the fog from the camera changes the wall by {}",
        largest(&plain, &fogged)
    );
    // The lamp is seen in the air where there is fog, so the pictures below test that too.
    let lit = FogSettings {
        lit: true,
        ..fog(FogMode::Exponential, 0.0)
    };
    let closed = require_gpu!(wall(NEAR, 0.0, Some(lit.clone()), LitAir::None));
    let in_air = require_gpu!(wall(NEAR, 0.0, Some(lit), LitAir::Volume));
    println!("the lamp in the air adds {}", largest(&closed, &in_air));
    assert!(largest(&closed, &in_air) > 0.01, "the lamp lights the fog");
    assert!(
        luma(middle(&plain)) > 0.01,
        "the wall is lit: {}",
        middle(&plain)
    );
    assert!(
        largest(&plain, &fogged) > 0.05,
        "this fog is seen on the wall"
    );
    for mode in [FogMode::Exponential, FogMode::ExponentialSquared] {
        for (lit, air) in [
            (false, LitAir::None),
            (true, LitAir::None),
            (true, LitAir::Volume),
        ] {
            let settings = FogSettings {
                lit,
                ..fog(mode, CLEAR)
            };
            let clear = require_gpu!(wall(NEAR, 0.0, Some(settings), air));
            let change = largest(&plain, &clear);
            println!("{mode:?}, lit {lit}, {air:?}: the wall changes by {change}");
            assert!(
                change == 0.0,
                "{mode:?}, lit {lit}, {air:?}: the wall changes by {change}"
            );
        }
    }
}

/// Criterion 2: the fog of what is farther counts from the clear distance.
#[test]
fn req_rnd_151_beyond_the_clear_distance_the_fog_counts_from_there() {
    let plain = middle(&require_gpu!(wall(FAR, 0.0, None, LitAir::None)));
    let way = DENSITY * (FAR - CLEAR);
    for (mode, seen) in [
        (FogMode::Exponential, (-way).exp()),
        (FogMode::ExponentialSquared, (-way * way).exp()),
    ] {
        let fogged = require_gpu!(wall(FAR, 0.0, Some(fog(mode, CLEAR)), LitAir::None));
        assert_near(middle(&fogged), through(plain, seen), &format!("{mode:?}"));
    }
}

/// Criterion 3: with fog that thins with height, the way that counts is the part beyond the
/// clear distance, at its own heights.
#[test]
fn req_rnd_151_the_clear_distance_holds_in_fog_that_thins_with_height() {
    let (height, falloff) = (5.0_f32, 0.1_f32);
    let plain = middle(&require_gpu!(wall(FAR, height, None, LitAir::None)));
    let settings = fog(FogMode::Exponential, CLEAR).with_height_fog(0.0, falloff);
    let fogged = require_gpu!(wall(FAR, height, Some(settings), LitAir::None));
    // A level ray stays at the height of the camera.
    let seen = (-DENSITY * (-falloff * height).exp() * (FAR - CLEAR)).exp();
    assert_near(middle(&fogged), through(plain, seen), "level, 5 m up");
}

/// Criterion 4: linear fog has its own start, and the clear distance changes nothing in it.
#[test]
fn req_rnd_151_linear_fog_ignores_the_clear_distance() {
    let without = require_gpu!(wall(
        NEAR,
        0.0,
        Some(fog(FogMode::Linear, 0.0)),
        LitAir::None
    ));
    let with = require_gpu!(wall(
        NEAR,
        0.0,
        Some(fog(FogMode::Linear, CLEAR)),
        LitAir::None
    ));
    assert!(
        largest(&without, &with) == 0.0,
        "linear fog changes by {}",
        largest(&without, &with)
    );
}

/// The picture of a glowing wall 35 m from the camera behind still water, in `fog` if any.
fn wall_over_water(fog: Option<FogSettings>) -> Option<Rgba32FImage> {
    let mut scene = TestScene::new(Vec3::new(0.0, 4.0, 5.0), Vec3::new(0.0, 1.0, -20.0));
    scene.exposed(0.0);
    scene
        .doc
        .spawn_plane()
        .position(0.0, 0.0, -45.0)
        .scale(200.0, 1.0, 200.0)
        .material(matte(0.0, 0.0, 0.0))
        .component("LevelWater", &LevelWater { ripples: 0.0 })
        .build();
    let (place, size) = (Vec3::new(0.0, 10.0, -30.5), Vec3::new(200.0, 20.0, 1.0));
    scene.cube(place, size, glowing(Vec3::ONE, 1.0));
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    if let Some(fog) = fog {
        renderer.world_mut().spawn((fog,));
    }
    Some(renderer.render_hdr(3).expect("a frame should render"))
}

/// Criterion 5: the mirror image of a wall in level water counts the clear distance once, along
/// the whole way of the light. The water is 15.5 m from the camera where it is read, and the
/// way on to the wall is 20.7 m: of the 36.2 m, those beyond 25 m are in the fog.
#[test]
fn req_rnd_151_a_mirror_image_in_level_water_counts_the_whole_way() {
    let scene = TestScene::new(Vec3::new(0.0, 4.0, 5.0), Vec3::new(0.0, 1.0, -20.0));
    let at = |light: &Rgba32FImage, place: Vec3| {
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        let p = light.get_pixel(x, y).0;
        Vec3::new(p[0], p[1], p[2])
    };
    let (on_water, on_wall) = (Vec3::new(0.0, 0.0, -10.0), Vec3::new(0.0, 6.0, -30.0));
    let plain = require_gpu!(wall_over_water(None));
    let (image, wall) = (at(&plain, on_water), at(&plain, on_wall));
    println!("without fog the wall is {wall} and its image {image}");
    assert!(luma(image) > 0.01, "the water mirrors the wall: {image}");
    let mirrored = image / wall;
    let clear = 25.0;
    let way = (36.22_f32 - clear) * DENSITY;
    let expected = mirrored * through(wall, (-way).exp());
    let settings = fog(FogMode::Exponential, clear);
    let fogged = at(&require_gpu!(wall_over_water(Some(settings))), on_water);
    println!("the image in fog is {fogged}, expected {expected}");
    for c in 0..3 {
        let ratio = fogged[c] / expected[c];
        assert!((ratio - 1.0).abs() < 0.03, "{fogged}, expected {expected}");
    }
}

/// A picture of one light.
pub(crate) fn flat(size: (u32, u32), light: [f32; 4]) -> Rgba32FImage {
    Rgba32FImage::from_pixel(size.0, size.1, image::Rgba(light))
}

// The comparisons of these tests, tested without a GPU: what is no picture of light is no
// equal picture.
#[test]
fn the_largest_difference_is_that_of_red_green_or_blue() {
    let grey = flat((2, 2), [0.5, 0.5, 0.5, 1.0]);
    let mut other = flat((2, 2), [0.5, 0.5, 0.5, 0.0]);
    assert_eq!(
        largest(&grey, &other),
        0.0,
        "what covers a pixel is no light"
    );
    other.get_pixel_mut(1, 1).0[2] = 0.75;
    assert_eq!(largest(&grey, &other), 0.25);
}

#[test]
#[should_panic(expected = "no number")]
fn the_largest_difference_refuses_a_channel_that_is_no_number() {
    let grey = flat((2, 2), [0.5, 0.5, 0.5, 1.0]);
    let none = flat((2, 2), [f32::NAN, f32::NAN, f32::NAN, 1.0]);
    largest(&grey, &none);
}

#[test]
#[should_panic(expected = "one size")]
fn the_largest_difference_refuses_pictures_of_two_sizes() {
    let grey = flat((2, 2), [0.5, 0.5, 0.5, 1.0]);
    largest(&grey, &flat((2, 1), [0.5, 0.5, 0.5, 1.0]));
}

#[test]
#[should_panic(expected = "no light to compare")]
fn a_light_below_nothing_is_near_no_other() {
    assert_near(Vec3::splat(-0.25), Vec3::splat(-0.25), "below nothing");
}

#[test]
#[should_panic(expected = "no light to compare")]
fn a_light_that_is_no_number_is_near_no_other() {
    assert_near(Vec3::splat(f32::NAN), Vec3::splat(0.5), "no number");
}
