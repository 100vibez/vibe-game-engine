//! Fog that leaves the sky as it is (REQ-RND-159, criterion 7).

use super::{assert_near, fog, knots};
use crate::clear_air::largest;
use crate::common::*;
use image::imageops::crop_imm;
use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::fog::{FogKnot, FogMode, FogSettings};
use vibe_engine::renderer::{DirectionalLight, LevelWater, Material, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

/// The light of the unlit fog, as the camera shows it.
const FOG: [f32; 3] = [0.6, 0.3, 0.1];
const DENSITY: f32 = 0.05;

fn exponential() -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: FOG,
        density: DENSITY,
        height_falloff: 0.0,
        lit: false,
        ..FogSettings::default()
    }
}

fn sun() -> DirectionalLight {
    DirectionalLight::new(Vec3::new(-1.0, -1.0, 0.0), Vec3::ONE).with_intensity(2.0)
}

/// A floor with a cube on it under the sky of a clear day, seen a little upwards: the upper
/// half of the picture is sky.
fn under_the_sky(fog: Option<&FogSettings>) -> Option<Rgba32FImage> {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 4.0, -20.0));
    scene.sky().sun(sun());
    scene.cube(
        Vec3::new(0.0, 1.0, -20.0),
        Vec3::splat(2.0),
        matte(0.5, 0.5, 0.5),
    );
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    if let Some(fog) = fog {
        renderer.world_mut().spawn((fog.clone(),));
    }
    Some(renderer.render_hdr(3).expect("a frame should render"))
}

fn at(light: &Rgba32FImage, (x, y): (u32, u32)) -> Vec3 {
    let p = light.get_pixel(x, y).0;
    Vec3::new(p[0], p[1], p[2])
}

/// The largest difference between two pictures in the rows `rows`, as `largest` finds it.
fn largest_in(a: &Rgba32FImage, b: &Rgba32FImage, rows: std::ops::Range<u32>) -> f32 {
    let (top, height) = (rows.start, rows.end - rows.start);
    let part = |light: &Rgba32FImage| crop_imm(light, 0, top, WIDTH, height).to_image();
    largest(&part(a), &part(b))
}

/// Criterion 7: with the setting, every pixel of the sky is that of the scene without fog, and
/// the objects keep their fog. By default the sky is seen through the fog. In fog of a curve
/// and in exponential fog.
#[test]
fn req_rnd_159_the_sky_can_be_left_as_it_is() {
    let plain = require_gpu!(under_the_sky(None));
    let scene = TestScene::new(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 4.0, -20.0));
    let cube = scene.pixel(Vec3::new(0.0, 1.0, -19.0), WIDTH, HEIGHT);
    let sky_rows = 0..HEIGHT / 3;
    for over in [fog(knots(), None), exponential()] {
        let alone = FogSettings {
            over_sky: false,
            ..over.clone()
        };
        let over = require_gpu!(under_the_sky(Some(&over)));
        let alone = require_gpu!(under_the_sky(Some(&alone)));
        let changed = largest_in(&plain, &over, sky_rows.clone());
        println!("the sky through the fog differs by {changed}");
        assert!(changed > 0.05, "by default the sky is seen through the fog");
        assert_eq!(largest_in(&plain, &alone, sky_rows.clone()), 0.0);
        let (in_fog, kept) = (at(&over, cube), at(&alone, cube));
        assert_eq!(kept, in_fog, "the cube keeps its fog");
        assert!((kept - at(&plain, cube)).abs().max_element() > 0.02);
    }
}

/// Still water under the sky, read 15.5 m from the camera where it mirrors the sky.
fn water_under_the_sky(fog: Option<&FogSettings>) -> Option<Rgba32FImage> {
    water_of(0.9, fog)
}

/// The same with water of a roughness. Rough water mirrors a wider part of the sky.
fn water_of(roughness: f32, fog: Option<&FogSettings>) -> Option<Rgba32FImage> {
    let water = Material {
        roughness,
        ..matte(0.0, 0.0, 0.0)
    };
    let mut scene = TestScene::new(Vec3::new(0.0, 4.0, 5.0), Vec3::new(0.0, 1.0, -20.0));
    scene.sky().sun(sun());
    scene
        .doc
        .spawn_plane()
        .position(0.0, 0.0, -45.0)
        .scale(200.0, 1.0, 200.0)
        .material(water)
        .component("LevelWater", &LevelWater { ripples: 0.0 })
        .build();
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    if let Some(fog) = fog {
        renderer.world_mut().spawn((fog.clone(),));
    }
    Some(renderer.render_hdr(3).expect("a frame should render"))
}

/// Criterion 7: the sky that still water mirrors is left alone as well: the water shows it
/// through the fog of the way to the water only.
#[test]
fn req_rnd_159_the_sky_in_still_water_is_left_as_it_is_too() {
    let scene = TestScene::new(Vec3::new(0.0, 4.0, 5.0), Vec3::new(0.0, 1.0, -20.0));
    let place = scene.pixel(Vec3::new(0.0, 0.0, -10.0), WIDTH, HEIGHT);
    let plain = at(&require_gpu!(water_under_the_sky(None)), place);
    assert!(luma(plain) > 0.01, "the water mirrors the sky: {plain}");
    let alone = FogSettings {
        over_sky: false,
        ..exponential()
    };
    let seen = (-DENSITY * 15.524_f32).exp();
    let expected = plain * seen + Vec3::from(FOG) * (1.0 - seen);
    let kept = at(&require_gpu!(water_under_the_sky(Some(&alone))), place);
    let over = at(
        &require_gpu!(water_under_the_sky(Some(&exponential()))),
        place,
    );
    println!("through the fog {over}");
    assert_near(kept, expected, "the image of the sky");
    assert!(
        (over - kept).abs().max_element() > 0.02,
        "by default it is in the fog"
    );
}

/// Criterion 7 in fog of a curve, whose depth counts from the camera: on the way to the water
/// and on from there it is counted once. The fog is black, and its depth stays as it is beyond
/// 40 m, so the image of the sky is seen through the last depth of the curve, whatever the
/// way; left alone, through the depth at the water, 15.5 m from the camera. The water is
/// smooth, so that it mirrors one place of the sky.
#[test]
fn req_rnd_159_the_sky_in_still_water_is_seen_through_a_curve_once() {
    let scene = TestScene::new(Vec3::new(0.0, 4.0, 5.0), Vec3::new(0.0, 1.0, -20.0));
    let place = scene.pixel(Vec3::new(0.0, 0.0, -10.0), WIDTH, HEIGHT);
    let plain = at(&require_gpu!(water_of(0.0, None)), place);
    assert!(luma(plain) > 0.01, "the water mirrors the sky: {plain}");
    let (near, far, last) = ([0.1, 0.2, 0.3], [0.3, 0.5, 0.7], [0.5, 0.8, 1.1]);
    let knots = vec![
        FogKnot::new(10.0, near),
        FogKnot::new(20.0, far),
        FogKnot::new(40.0, last),
        FogKnot::new(50.0, last),
    ];
    let over = FogSettings {
        color: [0.0; 3],
        ..fog(knots, None)
    };
    let alone = FogSettings {
        over_sky: false,
        ..over.clone()
    };
    let seen = |depth: [f32; 3]| plain * Vec3::from(depth).map(|depth| (-depth).exp());
    let whole = at(&require_gpu!(water_of(0.0, Some(&over))), place);
    assert_near(whole, seen(last), "through the whole curve");
    let kept = at(&require_gpu!(water_of(0.0, Some(&alone))), place);
    let at_water = [0, 1, 2].map(|c| near[c] + 0.5524 * (far[c] - near[c]));
    assert_near(kept, seen(at_water), "left alone, to the water");
    assert!(
        (whole - kept).abs().max_element() > 0.002,
        "{whole}, {kept}"
    );
}

#[test]
#[should_panic(expected = "no number")]
fn the_largest_difference_in_rows_refuses_a_channel_that_is_no_number() {
    let grey = crate::clear_air::flat((WIDTH, 2), [0.5, 0.5, 0.5, 1.0]);
    let none = crate::clear_air::flat((WIDTH, 2), [f32::NAN, 0.5, 0.5, 1.0]);
    largest_in(&grey, &none, 0..2);
}
