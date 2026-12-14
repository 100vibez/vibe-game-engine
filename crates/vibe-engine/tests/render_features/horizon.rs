//! The sky without a picture near the horizon and below it: the ground of the air, seen
//! through the air in front of it (REQ-RND-054).

use crate::air_model::{self, Air};
use crate::common::*;
use crate::daylight::{luminance, SUN, SUNNY};
use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{CameraExposure, DirectionalLight, Material, RenderConfig, Skybox};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// The elevation of the sun, in degrees, towards +X.
const ELEVATION: f64 = 45.0;
/// The vertical field of view of the camera that looks at the horizon, in degrees: 0.074
/// degrees per pixel, a sixth of a texel of the sky at the horizon.
const NARROW: f32 = 20.0;
/// The texels along a side of a face of the cube map of the sky without a picture
/// (`docs/rendering/ibl.md`).
const FACE: f64 = 256.0;
/// Elevations of the view, in degrees, from above the horizon to below it.
const ELEVATIONS: [f64; 10] = [3.0, 1.0, 0.5, 0.2, -0.2, -0.5, -1.0, -2.0, -5.0, -9.0];

/// A scene of the sky of a sunny day with the sun at [`ELEVATION`], seen from 2 m above the
/// ground with the field of view `fov`, towards `target`.
fn sky_scene(target: Vec3, fov: f32) -> SceneDocument {
    let mut doc = SceneDocument::new("horizon");
    doc.spawn("Camera")
        .position_vec(Vec3::new(0.0, 2.0, 0.0))
        .looking_at(target)
        .camera_perspective(fov)
        .component("CameraExposure", &CameraExposure::new(SUNNY))
        .build();
    doc.spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    let e = (ELEVATION as f32).to_radians();
    let towards = Vec3::new(e.cos(), e.sin(), 0.0);
    let light = DirectionalLight::new(-towards, Vec3::ONE).with_intensity(SUN);
    doc.spawn("Sun")
        .component("DirectionalLight", &light)
        .build();
    doc
}

fn picture(doc: SceneDocument) -> Option<Rgba32FImage> {
    // The camera of the document is the one that draws; `eye` and `target` are not used.
    let scene = TestScene {
        doc,
        eye: Vec3::ZERO,
        target: Vec3::NEG_Z,
    };
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    Some(renderer.render_hdr(2).expect("a frame should render"))
}

/// The light of a row of the picture in cd/m², the average of 8 pixels in its middle.
fn row_light(light: &Rgba32FImage, row: u32) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for x in WIDTH / 2 - 4..WIDTH / 2 + 4 {
        let p = light.get_pixel(x, row).0;
        for c in 0..3 {
            sum[c] += f64::from(p[c]);
        }
    }
    let exposure = f64::from(CameraExposure::new(SUNNY).exposure());
    sum.map(|s| s / 8.0 / exposure)
}

/// The row of the picture at `elevation` degrees, and the elevation of the middle of it.
fn row_at(elevation: f64) -> (u32, f64) {
    let half = (f64::from(NARROW) / 2.0).to_radians().tan();
    let y = 0.5 - 0.5 * elevation.to_radians().tan() / half;
    let row = (y * f64::from(HEIGHT)) as u32;
    let middle = (1.0 - 2.0 * (f64::from(row) + 0.5) / f64::from(HEIGHT)) * half;
    (row, middle.atan().to_degrees())
}

fn towards(elevation: f64) -> [f64; 3] {
    let e = elevation.to_radians();
    [0.0, e.sin(), -e.cos()]
}

/// What the model gives at `elevation` degrees towards -Z, read as the renderer reads its
/// cube map: between the middles of the two nearest rows of texels of the face -Z.
fn drawn(air: &mut Air, elevation: f64) -> [f64; 3] {
    let texel = (1.0 - elevation.to_radians().tan()) * FACE / 2.0 - 0.5;
    let (k, f) = (texel.floor(), texel - texel.floor());
    let middle = |k: f64| (1.0 - (2.0 * k + 1.0) / FACE).atan().to_degrees();
    let (a, b) = (
        air.radiance(towards(middle(k))),
        air.radiance(towards(middle(k + 1.0))),
    );
    [0, 1, 2].map(|c| (a[c] * (1.0 - f) + b[c] * f) * f64::from(SUN))
}

fn ratios(c: [f64; 3]) -> (f64, f64) {
    (c[0] / c[1], c[2] / c[1])
}

/// REQ-RND-054, criterion 1: from 3 degrees above the horizon to 9 degrees below it, the
/// sky has the luminance and the colour that the model gives. That is the edge at the
/// horizon and the change of colour below it.
#[test]
fn req_rnd_054_the_horizon_and_the_ground_below_it_are_those_of_the_model() {
    let doc = sky_scene(Vec3::new(0.0, 2.0, -100.0), NARROW);
    let light = require_gpu!(picture(doc));
    let mut air = Air::new(ELEVATION);
    let mut failures = Vec::new();
    for elevation in ELEVATIONS {
        let (row, middle) = row_at(elevation);
        let drawn_light = row_light(&light, row);
        let expected = drawn(&mut air, middle);
        let (lum, lum_expected) = (
            air_model::luminance(drawn_light),
            air_model::luminance(expected),
        );
        let (colour, colour_expected) = (ratios(drawn_light), ratios(expected));
        let line = format!(
            "{middle:6.2} deg: {lum:7.0} cd/m2 ({lum_expected:7.0}), r/g {:.3} ({:.3}), b/g {:.3} ({:.3})",
            colour.0, colour_expected.0, colour.1, colour_expected.1
        );
        println!("{line}");
        let close = (lum / lum_expected - 1.0).abs() < 0.05
            && (colour.0 - colour_expected.0).abs() < 0.03
            && (colour.1 - colour_expected.1).abs() < 0.03;
        if !close {
            failures.push(line);
        }
    }
    assert!(
        failures.is_empty(),
        "the sky differs from the model (measured, and the model in brackets):\n{}",
        failures.join("\n")
    );
}

/// The luminance in the middle of a picture of the sky towards `target`, with a matt floor
/// of `albedo`, or without a floor.
fn floor_light(target: Vec3, albedo: Option<f32>) -> Option<f32> {
    let mut doc = sky_scene(target, 60.0);
    if let Some(albedo) = albedo {
        let floor = Material {
            roughness: 1.0,
            ..matte(albedo, albedo, albedo)
        };
        doc.spawn_plane()
            .scale(60.0, 1.0, 60.0)
            .material(floor)
            .build();
    }
    Some(luminance(&picture(doc)?, (WIDTH / 2, HEIGHT / 2)))
}

/// REQ-RND-054, criterion 2: the ground of the sky, well below the horizon, is as bright as
/// a matt floor of its albedo under the same sun and sky. The floor also mirrors a little
/// light, which the ground of the sky does not: a black floor measures that part.
#[test]
fn req_rnd_054_the_ground_of_the_sky_is_as_bright_as_a_floor_of_its_albedo() {
    // Straight ahead and 26.6 degrees down: a floor there is 4.5 m away.
    let target = Vec3::new(0.0, 0.0, -4.0);
    let albedo = air_model::GROUND_ALBEDO as f32;
    let ground = require_gpu!(floor_light(target, None));
    let floor = require_gpu!(floor_light(target, Some(albedo)));
    let mirrored = require_gpu!(floor_light(target, Some(0.0)));
    let ratio = ground / (floor - mirrored);
    println!("ground {ground} cd/m2, floor {floor} cd/m2, of which mirrored {mirrored}");
    assert!(
        (ratio - 1.0).abs() < 0.05,
        "the ground of the sky has {ratio} of the luminance of a floor of its albedo"
    );
}
