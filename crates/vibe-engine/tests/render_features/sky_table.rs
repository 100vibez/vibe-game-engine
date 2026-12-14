//! The sky without a picture near the horizon, as the background shows it from its table of
//! the sky seen from the ground (REQ-RND-056): as sharp as the model gives it, and without a
//! line where a floor meets it.

use crate::air_model::{self, Air};
use crate::common::*;
use crate::daylight::{SUN, SUNNY};
use crate::horizon::{picture, row_light};
use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    Camera, CameraExposure, DirectionalLight, Material, Projection, Skybox,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// The elevation of the sun, in degrees, towards +X: 90 degrees from the view along -Z.
const ELEVATION: f64 = 45.0;
/// The vertical field of view, in degrees: 0.0093 degrees per pixel.
const FINE: f32 = 2.5;
/// How far above and below the horizontal the rows are measured, in degrees.
const BAND: f64 = 1.0;
/// The angle of the horizon of the ground below the horizontal, seen from the viewer of the
/// sky 10 m above it, in degrees.
const GROUND_HORIZON: f64 = -0.1016;
/// Rows this close to the horizon of the ground, in degrees, are left out: the sky and the
/// ground meet there in an edge, which no table and no picture draws sharper than a pixel.
const EDGE: f64 = 0.02;

/// The sky of a sunny day with the sun at [`ELEVATION`], seen from 2 m above the ground
/// along -Z with the vertical field of view `fov` in degrees, over a matt floor of albedo
/// 0.2 that reaches `floor` metres from the camera, or without a floor.
fn scene(fov: f32, floor: Option<f32>) -> SceneDocument {
    let mut doc = SceneDocument::new("sky table");
    let eye = Vec3::new(0.0, 2.0, 0.0);
    let camera = Camera {
        projection: Projection::Perspective {
            fov: fov.to_radians(),
            aspect: WIDTH as f32 / HEIGHT as f32,
            near: 1.0,
            far: 1_000_000.0,
        },
        ..Default::default()
    };
    doc.spawn("Camera")
        .position_vec(eye)
        .looking_at(eye + Vec3::NEG_Z)
        .camera(camera)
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
    if let Some(reach) = floor {
        let material = Material {
            roughness: 1.0,
            ..matte(0.2, 0.2, 0.2)
        };
        doc.spawn_plane()
            .scale(2.0 * reach, 1.0, 2.0 * reach)
            .material(material)
            .build();
    }
    doc
}

/// The elevation of the middle of a row, in degrees, for the field of view `fov`.
fn elevation_of(row: u32, fov: f32) -> f64 {
    let half = (f64::from(fov) / 2.0).to_radians().tan();
    let y = 1.0 - 2.0 * (f64::from(row) + 0.5) / f64::from(HEIGHT);
    (y * half).atan().to_degrees()
}

/// The rows of the picture within [`BAND`] of the horizontal, from the top.
fn band_rows(fov: f32) -> impl Iterator<Item = u32> {
    (0..HEIGHT).filter(move |&row| elevation_of(row, fov).abs() <= BAND)
}

fn ratios(c: [f64; 3]) -> (f64, f64) {
    (c[0] / c[1], c[2] / c[1])
}

/// REQ-RND-056, criterion 1: within a degree of the horizontal, each row of the sky has the
/// luminance and the colour that the model gives for its own direction, computed without
/// tables, except at the edge of the ground itself.
#[test]
fn req_rnd_056_the_sky_near_the_horizon_is_as_sharp_as_the_model() {
    let light = require_gpu!(picture(scene(FINE, None)));
    let mut air = Air::new(ELEVATION);
    let mut failures = Vec::new();
    let mut measured = 0;
    for row in band_rows(FINE) {
        let elevation = elevation_of(row, FINE);
        if (elevation - GROUND_HORIZON).abs() < EDGE {
            continue;
        }
        measured += 1;
        let e = elevation.to_radians();
        let model = air
            .radiance([0.0, e.sin(), -e.cos()])
            .map(|c| c * f64::from(SUN));
        let drawn = row_light(&light, row);
        let lum = air_model::luminance(drawn) / air_model::luminance(model);
        let (colour, model_colour) = (ratios(drawn), ratios(model));
        let line = format!(
            "{elevation:7.3} deg: luminance {lum:.4} of the model, r/g {:.3} ({:.3}), b/g {:.3} ({:.3})",
            colour.0, model_colour.0, colour.1, model_colour.1
        );
        println!("{line}");
        let close = (lum - 1.0).abs() < 0.02
            && (colour.0 - model_colour.0).abs() < 0.02
            && (colour.1 - model_colour.1).abs() < 0.02;
        if !close {
            failures.push(line);
        }
    }
    assert!(measured > 200, "only {measured} rows were measured");
    assert!(
        failures.is_empty(),
        "{} of {measured} rows differ from the model (the model's colour in brackets):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The luminance of each row of `light` within [`BAND`] of the horizontal, from the top,
/// with its elevation.
fn profile(light: &Rgba32FImage, fov: f32) -> Vec<(f64, f64)> {
    band_rows(fov)
        .map(|row| {
            (
                elevation_of(row, fov),
                air_model::luminance(row_light(light, row)),
            )
        })
        .collect()
}

/// REQ-RND-056, criterion 2: a floor that reaches 200 km meets the sky without a line. Going
/// up from the floor into the sky, no row is darker than the darker of the rows 0.05 degrees
/// below and above it by more than 0.5 %.
#[test]
fn req_rnd_056_a_floor_meets_the_sky_without_a_line() {
    let light = require_gpu!(picture(scene(FINE, Some(200_000.0))));
    let rows = profile(&light, FINE);
    let reach = (0.05 / (f64::from(FINE) / f64::from(HEIGHT))).round() as usize;
    let mut worst = (0.0_f64, 0.0);
    for (i, &(elevation, lum)) in rows.iter().enumerate().skip(reach) {
        let Some(&(_, below)) = rows.get(i + reach) else {
            break;
        };
        let above = rows[i - reach].1;
        let dip = 1.0 - lum / above.min(below);
        if dip > worst.0 {
            worst = (dip, elevation);
        }
    }
    for (elevation, lum) in rows.iter().filter(|(e, _)| e.abs() < 0.15) {
        println!("{elevation:7.3} deg: {lum:7.0} cd/m2");
    }
    println!("deepest dip {:.3} % at {:.3} deg", worst.0 * 100.0, worst.1);
    assert!(
        worst.0 < 0.005,
        "a line {:.2} % darker than the floor and the sky beside it, at {:.3} degrees",
        worst.0 * 100.0,
        worst.1
    );
}
