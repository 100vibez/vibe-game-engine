//! REQ-RND-172: a placed model with a tint of its own. Read as linear light before the
//! display curve, at unit exposure, from the two squares of a model: a thin leaf on the left
//! and a dull sheet on the right.
use super::{write_gltf, write_image};
use crate::common::*;
use serde_json::{json, Value};
use vibe_engine::ecs::With;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::{HeadlessRenderer, TextureCompression};
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, Material, Mesh, RenderConfig, Smoothing, Surface, Tint,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const TINT: Vec3 = Vec3::new(0.5, 0.8, 0.25);
/// What the leaf passes, by colour.
const SHARE: Vec3 = Vec3::new(0.1, 0.4, 0.2);
/// What each sheet reflects without a tint.
const GREY: f32 = 0.5;
/// What enters a surface that is not a metal, seen from straight ahead.
const ENTERED: f32 = 0.96;

/// A smooth sheet with two sides that reflects [`GREY`].
fn sheet() -> Value {
    json!({
        "pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":0,
            "baseColorFactor":[GREY,GREY,GREY,1]},
        "doubleSided":true
    })
}

fn leaf_and_sheet(name: &str) -> String {
    const EXTENSION: &str = "KHR_materials_diffuse_transmission";
    let mut leaf = sheet();
    leaf["extensions"][EXTENSION] = json!({
        "diffuseTransmissionFactor":0.4,"diffuseTransmissionColorFactor":[0.25,1.0,0.5]
    });
    write_gltf(
        name,
        json!({"extensionsUsed":[EXTENSION],"materials":[leaf,sheet()]}),
    )
}

/// The view of the two squares, under a sun that shines along `direction` with an irradiance
/// of pi.
fn view(direction: Vec3) -> TestScene {
    let mut view = TestScene {
        doc: SceneDocument::new("tint"),
        eye: Vec3::Z * 5.0,
        target: Vec3::ZERO,
    };
    let camera = view.doc.spawn("Camera").position_vec(view.eye);
    let camera = camera.looking_at(Vec3::ZERO);
    camera.camera_orthographic(4.).build();
    view.exposed(-1.2_f32.log2());
    let sun = DirectionalLight::new(direction, Vec3::ONE).with_intensity(std::f32::consts::PI);
    view.sun(sun);
    view
}

/// Puts the model into the scene, with a tint if there is one.
fn put(view: &mut TestScene, model: &str, place: Vec3, tint: Option<Vec3>) {
    let mut placed = view.doc.spawn("placed").mesh_asset(model);
    placed = placed.position_vec(place);
    if let Some(color) = tint {
        placed = placed.component("Tint", &Tint::new(color));
    }
    let _ = placed.build();
}

/// A renderer of the scene without light of the sky or the surroundings.
fn dark(view: &TestScene, surface: Surface) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        surface,
        // The same picture in every frame.
        smoothing: Smoothing::None,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.);
    let mut renderer = view.renderer_with(&config, TextureCompression::Off)?;
    let none = AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.,
    };
    renderer.world_mut().insert_resource(none);
    Some(renderer)
}

/// The light in the middle of the left and of the right square.
fn squares(picture: &image::Rgba32FImage) -> [Vec3; 2] {
    [-1., 1.].map(|side| {
        let column = WIDTH as f32 * 0.5 + side * HEIGHT as f32 / 4.0;
        Vec3::from_slice(&picture.get_pixel(column as u32, HEIGHT / 2).0)
    })
}

/// Within 3 % of the expected light, or within a thousandth for a dark one.
fn near(actual: Vec3, expected: Vec3, what: &str) {
    let allowed = (expected.max_element() * 0.03).max(0.001);
    assert!(
        actual.abs_diff_eq(expected, allowed),
        "{what}: {actual}, expected {expected}"
    );
}

/// At 60 degrees to the squares, so that the mirrored sun is not seen.
fn from_in_front() -> Vec3 {
    Vec3::new(0.0, -(0.75_f32.sqrt()), -0.5)
}

// REQ-RND-172, criteria 1 and 2
#[test]
fn req_rnd_172_a_tint_multiplies_what_every_part_reflects_and_passes() {
    let model = leaf_and_sheet("tint_parts");
    for surface in [Surface::Deferred, Surface::Forward] {
        for tint in [Vec3::ONE, TINT] {
            let what = format!("{surface:?}, {tint}");
            let mut front = view(from_in_front());
            put(&mut front, &model, Vec3::ZERO, Some(tint));
            let mut renderer = require_gpu!(dark(&front, surface));
            let [leaf, sheet] = squares(&renderer.render_hdr(2).expect("a picture"));
            let reflected = tint * GREY * ENTERED * 0.5;
            near(sheet, reflected, &what);
            // The leaf does not reflect what it passes.
            near(
                leaf,
                reflected * (1.0 - (SHARE * tint).max_element()),
                &what,
            );

            let mut behind = view(Vec3::Z);
            put(&mut behind, &model, Vec3::ZERO, Some(tint));
            let mut renderer = require_gpu!(dark(&behind, surface));
            let [leaf, sheet] = squares(&renderer.render_hdr(2).expect("a picture"));
            near(leaf, SHARE * tint * ENTERED, &what);
            near(sheet, Vec3::ZERO, &what);
        }
    }

    // Also with a material of the entity.
    let mut own = view(from_in_front());
    let plain = Material {
        base_color: Vec4::new(GREY, GREY, GREY, 1.0),
        roughness: 1.0,
        ..Default::default()
    };
    let cube = own.doc.spawn("cube").mesh_cube().material(plain);
    let _ = cube
        .uniform_scale(4.0)
        .component("Tint", &Tint::new(TINT))
        .build();
    let mut renderer = require_gpu!(dark(&own, Surface::Deferred));
    let [left, _] = squares(&renderer.render_hdr(2).expect("a picture"));
    let ratio = left / left.x * TINT.x;
    near(ratio, TINT, "a material of the entity");
}

// REQ-RND-172, criterion 5
#[test]
fn req_rnd_172_a_tint_leaves_the_glow_and_the_holes() {
    // On the left a lamp, on the right a sheet of which nothing is over the cutoff.
    let picture = write_image("tint_hole", [255, 255, 255, 100], [255, 255, 255, 100]);
    let glows = json!({
        "pbrMetallicRoughness":{"baseColorFactor":[0,0,0,1],"metallicFactor":0},
        "emissiveFactor":[0.5,0.5,0.5]
    });
    let hole = json!({
        "pbrMetallicRoughness":{"metallicFactor":0,"baseColorTexture":{"index":0}},
        "alphaMode":"MASK","alphaCutoff":0.5
    });
    let model = write_gltf(
        "tint_glow",
        json!({"materials":[glows,hole],"textures":[{"source":0}],"images":[{"uri":picture}]}),
    );
    let light = |tint| {
        let mut view = view(Vec3::Z);
        put(&mut view, &model, Vec3::ZERO, tint);
        let mut renderer = dark(&view, Surface::Deferred)?;
        Some(squares(&renderer.render_hdr(2).expect("a picture")))
    };
    let without = require_gpu!(light(None));
    assert!(without[0].min_element() > 0.01, "the lamp: {}", without[0]);
    // Brighter than white, which would lift the alpha over the cutoff.
    assert_eq!(require_gpu!(light(Some(Vec3::splat(3.0)))), without);
    assert_eq!(without[1], Vec3::ZERO);
}

// REQ-RND-172, criterion 4
#[test]
fn req_rnd_172_tinted_placements_are_drawn_together() {
    let model = leaf_and_sheet("tint_draws");
    let draws = |tints: [Option<Vec3>; 3]| {
        let mut view = view(from_in_front());
        for (at, tint) in tints.into_iter().enumerate() {
            put(&mut view, &model, Vec3::NEG_Z * at as f32, tint);
        }
        let mut renderer = dark(&view, Surface::Deferred)?;
        renderer.run(2).expect("frames");
        let counts = renderer.frame_counts();
        Some((counts.draw_calls, counts.camera))
    };
    let without = require_gpu!(draws([None; 3]));
    // A draw for each of the two materials.
    assert_eq!(without.1.draw_calls, 2);
    let with = require_gpu!(draws([Some(TINT), None, Some(Vec3::splat(0.7))]));
    assert_eq!(with, without);
}

// REQ-RND-172, criterion 6
#[test]
fn req_rnd_172_a_tint_comes_and_goes() {
    let model = leaf_and_sheet("tint_comes");
    let mut view = view(from_in_front());
    put(&mut view, &model, Vec3::ZERO, None);
    let mut renderer = require_gpu!(dark(&view, Surface::Deferred));
    let without = renderer.render_hdr(2).expect("a picture");
    let world = renderer.world_mut();
    let mut placed = world.query_filtered::<vibe_engine::ecs::Entity, With<Mesh>>();
    let placed = placed.iter(world).next().expect("the model");

    // White is as none, to the byte.
    renderer.world_mut().insert(placed, Tint::default());
    assert_eq!(renderer.render_hdr(2).expect("a picture"), without);
    for tint in [TINT, Vec3::new(1.0, 0.5, 0.5)] {
        renderer.world_mut().insert(placed, Tint::new(tint));
        let [_, sheet] = squares(&renderer.render_hdr(2).expect("a picture"));
        near(sheet, squares(&without)[1] * tint, "a tint in play");
    }
    renderer.world_mut().remove::<Tint>(placed);
    assert_eq!(renderer.render_hdr(2).expect("a picture"), without);
}
