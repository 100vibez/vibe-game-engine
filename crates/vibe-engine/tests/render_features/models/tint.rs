//! REQ-RND-172: a placed model with a tint of its own. Read as linear light before the
//! display curve, at unit exposure, from the two squares of a model: a thin leaf on the left
//! and a dull sheet on the right.
use super::{write_gltf, write_image};
use crate::common::*;
use serde_json::{json, Value};
use vibe_engine::ecs::With;
use vibe_engine::math::Vec3;
use vibe_engine::render::{HeadlessRenderer, TextureCompression};
use vibe_engine::renderer::{
    AmbientLight, DebugVisualization, DirectionalLight, Material, Mesh, RenderConfig, Smoothing,
    Surface, Tint,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

#[path = "tint_in_mirrors.rs"]
mod in_mirrors;

const EXTENSION: &str = "KHR_materials_diffuse_transmission";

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
    let config = RenderConfig {
        surface,
        ..Default::default()
    };
    dark_with(view, config)
}

fn dark_with(view: &TestScene, mut config: RenderConfig) -> Option<HeadlessRenderer> {
    // The same picture in every frame.
    config.smoothing = Smoothing::None;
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
}

// REQ-RND-172, criterion 1
#[test]
fn req_rnd_172_a_tint_works_on_a_material_of_the_entity() {
    let light = |surface, base_color: Vec3, tint| {
        let mut own = view(from_in_front());
        let plain = Material {
            base_color: base_color.extend(1.0),
            roughness: 1.0,
            ..Default::default()
        };
        let mut cube = own.doc.spawn("cube").mesh_cube().material(plain);
        if let Some(tint) = tint {
            cube = cube.component("Tint", &Tint::new(tint));
        }
        let _ = cube.uniform_scale(4.0).build();
        let mut renderer = dark(&own, surface)?;
        Some(squares(&renderer.render_hdr(2).expect("a picture"))[0])
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        // A colour above white ends at white, also with a tint that only darkens.
        let bright = Vec3::new(2.0, 0.3, 0.2);
        let expected = require_gpu!(light(surface, Vec3::new(1.0, 0.3, 0.2), None));
        let tinted = require_gpu!(light(surface, bright, Some(Vec3::new(0.75, 1.0, 1.0))));
        near(tinted, expected, &format!("{surface:?}, above white"));
        // The same light as from a material that has the colour by itself.
        let expected = require_gpu!(light(surface, TINT * GREY, None));
        let tinted = require_gpu!(light(surface, Vec3::splat(GREY), Some(TINT)));
        assert!(expected.min_element() > 0.03, "{surface:?}: {expected}");
        near(tinted, expected, &format!("{surface:?}"));
    }
}

// REQ-RND-172, criteria 1 and 2
#[test]
fn req_rnd_172_a_tint_above_one_ends_at_white() {
    // The left leaf has a part of its share in the alpha of a picture, the right one all of it in
    // the factor.
    let alpha = 128;
    let share = 0.8 * f32::from(alpha) / 255.0;
    let picture = write_image("tint_share", [0, 0, 0, alpha], [0, 0, 0, alpha]);
    let (mut left, mut right) = (sheet(), sheet());
    left["extensions"][EXTENSION] =
        json!({"diffuseTransmissionFactor":0.8,"diffuseTransmissionTexture":{"index":0}});
    right["extensions"][EXTENSION] = json!({ "diffuseTransmissionFactor": share });
    let leaves = write_gltf(
        "tint_shares",
        json!({"extensionsUsed":[EXTENSION],"materials":[left,right],
            "textures":[{"source":0}],"images":[{"uri":picture}]}),
    );
    let sheets = leaf_and_sheet("tint_above_one");
    for surface in [Surface::Deferred, Surface::Forward] {
        for tint in [1.0_f32, 1.5, 2.0, 3.0] {
            let what = format!("{surface:?}, {tint}");
            let light = |model: &str, direction| {
                let mut view = view(direction);
                put(&mut view, model, Vec3::ZERO, Some(Vec3::splat(tint)));
                let mut renderer = dark(&view, surface)?;
                Some(squares(&renderer.render_hdr(2).expect("a picture")))
            };
            let [_, sheet] = require_gpu!(light(&sheets, from_in_front()));
            let reflected = (GREY * tint).min(1.0) * ENTERED * 0.5;
            near(sheet, Vec3::splat(reflected), &what);
            let passed = Vec3::splat((share * tint).min(1.0) * ENTERED);
            for leaf in require_gpu!(light(&leaves, Vec3::Z)) {
                near(leaf, passed, &format!("{what}, passed"));
            }
        }
    }
}

// REQ-RND-172, criterion 1
#[test]
fn req_rnd_172_black_stays_black_with_the_largest_tint() {
    let halves = split_texture("tint_black_half", [0, 0, 0, 255], [128, 128, 128, 255]);
    let bright = Material {
        base_color: Vec3::splat(2.0).extend(1.0),
        roughness: 1.0,
        ..Default::default()
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        let mut scene = view(from_in_front());
        let cube = scene.doc.spawn("cube").mesh_cube();
        let cube = cube.material(bright.clone().with_base_color_texture(halves.clone()));
        let tint = Tint::new(Vec3::splat(f32::MAX));
        let _ = cube.component("Tint", &tint).uniform_scale(4.0).build();
        let mut renderer = require_gpu!(dark(&scene, surface));
        // The two halves of the face, which fills the height of the picture.
        let [black, grey] = squares(&renderer.render_hdr(2).expect("a picture"));
        assert!(black.max_element() < 0.05, "{surface:?}: black is {black}");
        assert!(grey.min_element() > 0.4, "{surface:?}: grey is {grey}");
    }
}

// REQ-RND-172, criterion 1, in the view of the colours without light (REQ-RND-082, criterion 2)
#[test]
fn req_rnd_172_a_blended_colour_ends_at_white_without_light() {
    let pane = |tone: f32| {
        json!({
            "pbrMetallicRoughness":{"metallicFactor":0,"baseColorFactor":[tone,tone,tone,0.5]},
            "alphaMode":"BLEND"
        })
    };
    let model = write_gltf("tint_panes", json!({"materials":[pane(GREY),pane(1.0)]}));
    let shown = |tint| {
        let mut panes = view(from_in_front());
        put(&mut panes, &model, Vec3::ZERO, tint);
        let mut config = RenderConfig::default();
        config.debug.mode = Some(DebugVisualization::Unlit);
        let picture = dark_with(&panes, config)?.render(2).expect("a picture");
        let columns = [WIDTH / 2 - HEIGHT / 4, WIDTH / 2 + HEIGHT / 4];
        Some(columns.map(|column| *picture.get_pixel(column, HEIGHT / 2)))
    };
    let [grey, white] = require_gpu!(shown(None));
    assert_ne!(grey, white);
    assert_eq!(require_gpu!(shown(Some(Vec3::splat(3.0)))), [white, white]);
}

// REQ-RND-172, criterion 7
#[test]
fn req_rnd_172_a_channel_that_is_no_number_leaves_the_others_in_a_scene() {
    let model = leaf_and_sheet("tint_odd");
    let mut scene = view(from_in_front());
    let odd = Vec3::new(f32::NAN, 0.5, 0.25);
    put(&mut scene, &model, Vec3::ZERO, Some(odd));
    let mut renderer = require_gpu!(dark(&scene, Surface::Deferred));
    let [_, sheet] = squares(&renderer.render_hdr(2).expect("a picture"));
    let reflected = Vec3::new(1.0, 0.5, 0.25) * GREY * ENTERED * 0.5;
    near(sheet, reflected, "one channel is no number");
}

// REQ-RND-172, criterion 5
#[test]
fn req_rnd_172_a_tint_leaves_the_glow_and_the_holes() {
    // On the left a lamp, on the right a sheet with this alpha, which is drawn from a half on.
    let light = |alpha: u8, tint| {
        let name = format!("tint_hole_{alpha}");
        let picture = write_image(&name, [255, 255, 255, alpha], [255, 255, 255, alpha]);
        let glows = json!({
            "pbrMetallicRoughness":{"baseColorFactor":[0,0,0,1],"metallicFactor":0},
            "emissiveFactor":[0.5,0.5,0.5]
        });
        let cut = json!({
            "pbrMetallicRoughness":{"metallicFactor":0,"baseColorTexture":{"index":0}},
            "alphaMode":"MASK","alphaCutoff":0.5
        });
        let model = write_gltf(
            &name,
            json!({"materials":[glows,cut],"textures":[{"source":0}],"images":[{"uri":picture}]}),
        );
        let mut view = view(from_in_front());
        put(&mut view, &model, Vec3::ZERO, tint);
        let mut renderer = dark(&view, Surface::Deferred)?;
        Some(squares(&renderer.render_hdr(2).expect("a picture")))
    };
    // Brighter than white, which would lift the alpha over the cutoff.
    let bright = Some(Vec3::splat(3.0));
    let [lamp, hole] = require_gpu!(light(100, None));
    assert!(lamp.min_element() > 0.01, "the lamp: {lamp}");
    assert_eq!(hole, Vec3::ZERO);
    assert_eq!(require_gpu!(light(100, bright)), [lamp, hole]);
    // Where the sheet is drawn, it is seen, and the lamp is the same.
    let [beside, drawn] = require_gpu!(light(255, bright));
    assert_eq!(beside, lamp);
    assert!(drawn.min_element() > 0.3, "the sheet: {drawn}");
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
