//! The air between the camera and the surfaces of a scene (REQ-RND-055): far surfaces are seen
//! through the air of the sky without a picture, near ones nearly as they are.

use crate::air_model::{self, Air};
use crate::common::*;
use crate::daylight::{SUN, SUNNY};
use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    AerialPerspective, Camera, CameraExposure, DirectionalLight, Material, Projection,
    RenderConfig, Skybox,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// The elevation of the sun, in degrees, towards +X: 90 degrees from the view along -Z.
const ELEVATION: f64 = 45.0;
/// The vertical field of view, in degrees: 0.074 degrees per pixel.
const NARROW: f32 = 20.0;
/// The side of the floor, in metres: it reaches 30 km from the camera.
const FLOOR: f32 = 60_000.0;

/// A camera `height` m above a floor of `albedo`, under the sun at [`ELEVATION`] and the sky
/// without a picture, looking along -Z and `down` degrees below the horizontal.
fn floor_scene(height: f32, down: f32, albedo: f32) -> SceneDocument {
    floor_under(&Skybox::procedural(), height, down, albedo)
}

/// [`floor_scene`] under `sky`.
fn floor_under(sky: &Skybox, height: f32, down: f32, albedo: f32) -> SceneDocument {
    let projection = Projection::Perspective {
        fov: NARROW.to_radians(),
        near: 1.0,
        far: 100_000.0,
    };
    floor_seen(sky, projection, (height, down), albedo)
}

/// The floor of [`floor_under`], seen with `projection` from `height` m, `down` degrees below
/// the horizontal.
fn floor_seen(
    sky: &Skybox,
    projection: Projection,
    (height, down): (f32, f32),
    albedo: f32,
) -> SceneDocument {
    let mut doc = SceneDocument::new("aerial perspective");
    let eye = Vec3::new(0.0, height, 0.0);
    let d = down.to_radians();
    let camera = Camera {
        projection,
        ..Default::default()
    };
    doc.spawn("Camera")
        .position_vec(eye)
        .looking_at(eye + Vec3::new(0.0, -d.sin(), -d.cos()))
        .camera(camera)
        .component("CameraExposure", &CameraExposure::new(SUNNY))
        .build();
    doc.spawn("Sky").component("Skybox", sky).build();
    let e = (ELEVATION as f32).to_radians();
    let towards = Vec3::new(e.cos(), e.sin(), 0.0);
    let light = DirectionalLight::new(-towards, Vec3::ONE).with_intensity(SUN);
    doc.spawn("Sun")
        .component("DirectionalLight", &light)
        .build();
    let floor = Material {
        roughness: 1.0,
        ..matte(albedo, albedo, albedo)
    };
    doc.spawn_plane()
        .scale(FLOOR, 1.0, FLOOR)
        .material(floor)
        .build();
    doc
}

/// The picture of `doc` in cd/m², with or without the air.
fn picture(doc: SceneDocument, air: bool) -> Option<Rgba32FImage> {
    let scene = TestScene {
        doc,
        eye: Vec3::ZERO,
        target: Vec3::NEG_Z,
    };
    let mut config = RenderConfig::default();
    if !air {
        config.aerial_perspective = AerialPerspective::None;
    }
    let mut renderer = scene.renderer(&config)?;
    let mut light = renderer.render_hdr(2).expect("a frame should render");
    let exposure = CameraExposure::new(SUNNY).exposure();
    for p in light.pixels_mut() {
        p.0[..3].iter_mut().for_each(|c| *c /= exposure);
    }
    Some(light)
}

/// The light of a row in its middle, the average of 4 pixels.
fn row_light(light: &Rgba32FImage, row: u32) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for x in WIDTH / 2 - 2..WIDTH / 2 + 2 {
        let p = light.get_pixel(x, row).0;
        (0..3).for_each(|c| sum[c] += f64::from(p[c]) / 4.0);
    }
    sum
}

/// The row of the picture `below` degrees below the horizontal, for a camera that looks
/// `down` degrees down, and the angle below the horizontal of the middle of that row.
fn row_below(down: f64, below: f64) -> (u32, f64) {
    let half = (f64::from(NARROW) / 2.0).to_radians().tan();
    let y = 0.5 + 0.5 * (below - down).to_radians().tan() / half;
    let row = (y * f64::from(HEIGHT)) as u32;
    let middle = (2.0 * (f64::from(row) + 0.5) / f64::from(HEIGHT) - 1.0) * half;
    (row, down + middle.atan().to_degrees())
}

fn ratios(c: [f64; 3]) -> (f64, f64) {
    (c[0] / c[1], c[2] / c[1])
}

/// Four pictures of floors of albedo 0.2 and 0.8, each with and without the air.
fn four_pictures(height: f32, down: f32) -> Option<[Rgba32FImage; 4]> {
    let shot = |albedo, air| picture(floor_scene(height, down, albedo), air);
    Some([
        shot(0.2, true)?,
        shot(0.2, false)?,
        shot(0.8, true)?,
        shot(0.8, false)?,
    ])
}

/// The four pictures of [`four_pictures`], seen with `projection`.
fn pictures_of(projection: Projection, height: f32, down: f32) -> Option<[Rgba32FImage; 4]> {
    let sky = Skybox::procedural();
    let shot = |albedo, air| picture(floor_seen(&sky, projection, (height, down), albedo), air);
    Some([
        shot(0.2, true)?,
        shot(0.2, false)?,
        shot(0.8, true)?,
        shot(0.8, false)?,
    ])
}

/// The air of a row, as the pictures show it: what passes, from the difference of the two
/// floors, and the light that the air adds.
fn measured_air(pictures: &[Rgba32FImage; 4], row: u32) -> ([f64; 3], [f64; 3]) {
    let [dark_on, dark_off, light_on, light_off] = pictures.each_ref().map(|p| row_light(p, row));
    let through = [0, 1, 2].map(|c| (light_on[c] - dark_on[c]) / (light_off[c] - dark_off[c]));
    let added = [0, 1, 2].map(|c| dark_on[c] - dark_off[c] * through[c]);
    (through, added)
}

/// REQ-RND-055, criterion 1: from 100 m above a floor, the floor 1 to 20 km away is seen
/// through the air that the model gives: the part of its light that passes is within 1 % of
/// the model's in each colour, the light that the air adds within 2 % in luminance and 0.02
/// in its ratios of red and blue to green.
#[test]
fn req_rnd_055_a_far_surface_is_seen_through_the_air_of_the_model() {
    let (height, down) = (100.0, 3.0);
    let pictures = require_gpu!(four_pictures(height, down));
    let mut air = Air::new(ELEVATION);
    let mut failures = Vec::new();
    for distance in [1.0, 2.0, 5.0, 10.0, 20.0] {
        let (row, below) = row_below(f64::from(down), (0.1_f64 / distance).atan().to_degrees());
        let b = below.to_radians();
        let way = 0.1 / b.tan() / b.cos();
        let (through, added) = measured_air(&pictures, row);
        let (model_through, model_added) = air.between(0.1, [0.0, -b.sin(), -b.cos()], way);
        let model_added = model_added.map(|c| c * f64::from(SUN));
        let lum = air_model::luminance(added) / air_model::luminance(model_added);
        let (colour, model_colour) = (ratios(added), ratios(model_added));
        let line = format!(
            "{way:5.2} km: passes {:.4} {:.4} {:.4} ({:.4} {:.4} {:.4}), adds {:6.0} cd/m2 ({:6.0}), r/g {:.3} ({:.3}), b/g {:.3} ({:.3})",
            through[0], through[1], through[2],
            model_through[0], model_through[1], model_through[2],
            air_model::luminance(added), air_model::luminance(model_added),
            colour.0, model_colour.0, colour.1, model_colour.1
        );
        println!("{line}");
        let passes = (0..3).all(|c| (through[c] / model_through[c] - 1.0).abs() < 0.01);
        let adds = (lum - 1.0).abs() < 0.02
            && (colour.0 - model_colour.0).abs() < 0.02
            && (colour.1 - model_colour.1).abs() < 0.02;
        if !(passes && adds) {
            failures.push(line);
        }
    }
    assert!(
        failures.is_empty(),
        "the air in front of the floor differs from the model (measured, and the model in brackets):\n{}",
        failures.join("\n")
    );
}

/// REQ-RND-055, criterion 2: at the scale of a courtyard the air is nearly invisible. From
/// 1.7 m, the floor 30 m away changes by less than 0.5 % of its luminance.
#[test]
fn req_rnd_055_at_the_scale_of_a_courtyard_the_air_is_nearly_invisible() {
    let (height, down) = (1.7_f32, 3.0_f32);
    let below = (f64::from(height) / 30.0).atan().to_degrees();
    let (row, _) = row_below(f64::from(down), below);
    let with = require_gpu!(picture(floor_scene(height, down, 0.2), true));
    let without = require_gpu!(picture(floor_scene(height, down, 0.2), false));
    let (with, without) = (row_light(&with, row), row_light(&without, row));
    let change = air_model::luminance(with) / air_model::luminance(without) - 1.0;
    println!("the floor 30 m away changes by {:.3} %", change * 100.0);
    assert!(
        change.abs() < 0.005,
        "the air changes the floor 30 m away by {:.2} %",
        change * 100.0
    );
}

/// A picture of a sky: 0.4 above the horizon and 0.1 below it.
fn write_sky_picture() -> String {
    let (width, height) = (64, 32);
    let picture = image::Rgb32FImage::from_fn(width, height, |_, y| {
        image::Rgb([if y < height / 2 { 0.4 } else { 0.1 }; 3])
    });
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("air_sky.hdr");
    picture.save(&path).expect("save the sky");
    path.to_string_lossy().into_owned()
}

/// REQ-RND-055, criterion 3: with a picture of the sky, whose air is not known, the floor
/// 1 to 20 km away is seen as it is.
#[test]
fn req_rnd_055_with_a_picture_of_the_sky_surfaces_are_seen_as_they_are() {
    let sky = Skybox::from_picture(write_sky_picture().as_str()).with_illuminance(15_000.0);
    let doc = || floor_under(&sky, 100.0, 3.0, 0.2);
    let with = require_gpu!(picture(doc(), true));
    let without = require_gpu!(picture(doc(), false));
    let differ = with
        .pixels()
        .zip(without.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differ, 0, "{differ} pixels differ");
}

/// The height of the view of [`req_rnd_055_an_orthographic_view_sees_the_air_from_its_plane`],
/// in metres.
const ORTHOGRAPHIC_VIEW: f32 = 600.0;

/// REQ-RND-055, criterion 5: an orthographic camera 1 km above the floor, looking 10 degrees
/// down, sees each place of the floor through the air between the place and the plane of the
/// camera, along the view: each row of the picture through the air of the model from a point
/// of that plane, 0.7 to 1.3 km high, 4 to 7.5 km to the floor, within the limits of
/// criterion 1.
#[test]
fn req_rnd_055_an_orthographic_view_sees_the_air_from_its_plane() {
    let (height, down) = (1000.0_f32, 10.0_f32);
    let projection = Projection::Orthographic {
        height: ORTHOGRAPHIC_VIEW,
        near: 1.0,
        far: 100_000.0,
    };
    let pictures = require_gpu!(pictures_of(projection, height, down));
    let a = f64::from(down).to_radians();
    let direction = [0.0, -a.sin(), -a.cos()];
    let mut air = Air::new(ELEVATION);
    let mut failures = Vec::new();
    for part in [0.15, 0.5, 0.85] {
        let row = (part * f64::from(HEIGHT)) as u32;
        let ndc = 1.0 - 2.0 * (f64::from(row) + 0.5) / f64::from(HEIGHT);
        let start = f64::from(height) + ndc * f64::from(ORTHOGRAPHIC_VIEW) / 2.0 * a.cos();
        let way = start / a.sin() * 0.001;
        let (through, added) = measured_air(&pictures, row);
        let (model_through, model_added) = air.between(start * 0.001, direction, way);
        let model_added = model_added.map(|c| c * f64::from(SUN));
        let lum = air_model::luminance(added) / air_model::luminance(model_added);
        let line = format!(
            "from {start:4.0} m, {way:4.2} km: passes {:.4} {:.4} {:.4} ({:.4} {:.4} {:.4}), adds {:.3} of the model",
            through[0], through[1], through[2],
            model_through[0], model_through[1], model_through[2], lum
        );
        println!("{line}");
        let passes = (0..3).all(|c| (through[c] / model_through[c] - 1.0).abs() < 0.01);
        if !(passes && (lum - 1.0).abs() < 0.02) {
            failures.push(line);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn req_rnd_093_water_reads_the_same_air_as_the_ground() {
    use vibe_engine::renderer::LevelWater;
    use vibe_engine::scene::ComponentData;
    // At nadir the mirror reflects only about two percent. At 2 km the added
    // atmospheric light should be close to that of adjacent black ground.
    let mut doc = floor_scene(2000., 85., 0.);
    let ground = require_gpu!(picture(doc.clone(), true));
    let clear_ground = picture(doc.clone(), false).expect("same GPU");
    doc.entities.last_mut().expect("floor").components.insert(
        "LevelWater".into(),
        ComponentData::from_value(&LevelWater { ripples: 0. }).expect("water"),
    );
    let water = picture(doc.clone(), true).expect("same GPU");
    let clear_water = picture(doc, false).expect("same GPU");
    let centre = |p: &Rgba32FImage| Vec3::from_slice(&p.get_pixel(WIDTH / 2, HEIGHT / 2).0[..3]);
    let a = centre(&ground) - centre(&clear_ground);
    let b = centre(&water) - centre(&clear_water);
    assert!(
        a.length() > 1. && a.distance(b) < 0.2 * a.length(),
        "ground {a}, water {b}"
    );
}
