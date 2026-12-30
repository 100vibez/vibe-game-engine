//! REQ-RND-168, criterion 5: the far side of a thin surface (REQ-RND-154) that looks down
//! receives the ground, too.

use serde_json::json;
use vibe_engine::renderer::LightThrough;

use super::*;
use crate::models::write_gltf;

const EXTENSION: &str = "KHR_materials_diffuse_transmission";
/// The share of the light that the thin square passes, by colour: a factor of 0.4 and a
/// colour.
const SHARE: Vec3 = Vec3::new(0.1, 0.4, 0.2);
/// The middles of the thin square and of the one beside it that passes no light.
const THIN: Vec3 = Vec3::new(-1.0, 3.0, 0.0);
const PLAIN: Vec3 = Vec3::new(1.0, 3.0, 0.0);

/// A model of two rough white squares with two sides, of which the left one is thin.
fn squares() -> String {
    let plain = json!({
        "pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":1,
            "baseColorFactor":[1,1,1,1]},
        "doubleSided":true
    });
    let mut thin = plain.clone();
    thin["extensions"][EXTENSION] = json!({
        "diffuseTransmissionFactor":0.4,"diffuseTransmissionColorFactor":[0.25,1.0,0.5]
    });
    let file = json!({"extensionsUsed":[EXTENSION],"materials":[thin,plain]});
    write_gltf("ground_colour_thin", file)
}

/// The squares level in the air with their near side up, seen from above at the angle at
/// which the faces of the block are seen. Their far side looks down.
fn level_squares(model: &str, light: Light) -> TestScene {
    let eye = THIN + (Face::Up.eye() - Face::Up.middle());
    let mut scene = TestScene::new(eye, THIN);
    let squares = scene.doc.spawn("Squares").position(0.0, THIN.y, 0.0);
    let squares = squares.rotation_degrees(-90.0, 0.0, 0.0);
    squares.mesh_asset(model).build();
    light.light(&mut scene);
    scene
}

/// What the colour of the ground adds to the light of the thin square and of the plain one.
fn gains(model: &str, config: &RenderConfig) -> Option<[Vec3; 2]> {
    let day = Light::DAY;
    let scene = level_squares(model, day);
    let without = picture(&scene, config)?;
    let with = picture(&level_squares(model, day.with_ground()), config)?;
    Some([THIN, PLAIN].map(|place| at(&with, &scene, place) - at(&without, &scene, place)))
}

// REQ-RND-168, criterion 5
#[test]
fn req_rnd_168_the_far_side_of_a_thin_surface_that_looks_down_receives_the_ground() {
    let model = squares();
    for surface in BOTH_WAYS {
        let config = Light::DAY.config(surface);
        let [thin, plain] = require_gpu!(gains(&model, &config));
        // What a face of the same white that looks down gains, of which the square passes
        // its share.
        let below = gain(Face::Down, Light::DAY, &config).expect("same GPU");
        println!("{surface:?}: the ground adds {thin} through the thin square, {below} below");
        assert!(below.abs().max_element() > 0.05, "{surface:?}: no gain");
        assert_near(thin, SHARE * below, &format!("{surface:?}, thin"));
        assert_eq!(plain, Vec3::ZERO, "{surface:?}: a face that looks up");

        // Where only the directional lights pass, the far side reads no sky and no ground.
        let directional = RenderConfig {
            light_through: LightThrough::Directional,
            ..config
        };
        let [thin, _] = gains(&model, &directional).expect("same GPU");
        assert_eq!(thin, Vec3::ZERO, "{surface:?}: directional lights alone");
    }
}
