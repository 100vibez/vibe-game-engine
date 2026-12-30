//! Layers of scanned ground on the surface of a mesh (REQ-RND-167).
//!
//! The models are two squares of 2 m that face the camera. Both of their texture coordinates go
//! from 0 to 1 across a square, with down growing as in a picture. So the second ones, which are
//! metres to the layers, say that a square is one metre wide.

use serde_json::{json, Value};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{DirectionalLight, RenderConfig, Surface};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::models::{two_squares, write_file, write_image};

const RED: [u8; 4] = [200, 20, 20, 255];
const GREEN: [u8; 4] = [20, 200, 20, 255];
const BLUE: [u8; 4] = [20, 20, 200, 255];
/// Upright, rough and open.
const LEVEL: [u8; 4] = [128, 128, 230, 255];

/// The middles of the left and of the right half of the left square.
const HALVES: [Vec3; 2] = [Vec3::new(-1.5, 0.0, 0.0), Vec3::new(-0.5, 0.0, 0.0)];

/// A colour with a height in its alpha.
fn high([r, g, b, _]: [u8; 4], height: u8) -> [u8; 4] {
    [r, g, b, height]
}

/// What a test changes in the ground: the left and the right half of each picture.
struct Ground {
    mask: [u8; 4],
    colours: [[[u8; 4]; 2]; 2],
    detail: [u8; 4],
    /// How much of the tone of the baked colour the layers take.
    tone: f32,
    /// The transform of the baked normal map, which lies on the second coordinates.
    placed: Option<Value>,
}

/// Red ground alone.
fn red() -> Ground {
    Ground {
        mask: [255, 0, 0, 0],
        colours: [[high(RED, 128); 2], [high(GREEN, 128); 2]],
        detail: LEVEL,
        tone: 0.0,
        placed: None,
    }
}

/// Writes a model whose baked colour is blue, with two layers of ground over it.
fn write(name: &str, ground: &Ground) -> String {
    let picture = |what: &str, [left, right]: [[u8; 4]; 2]| {
        let file = write_image(&format!("ground_{name}_{what}"), left, right);
        json!({ "uri": file })
    };
    let images = [
        picture("baked", [BLUE; 2]),
        picture("mask", [ground.mask; 2]),
        picture("first", ground.colours[0]),
        picture("second", ground.colours[1]),
        picture("detail", [ground.detail; 2]),
        picture("level", [[128, 128, 255, 255]; 2]),
    ];
    let sources: Vec<_> = (0..images.len()).map(|i| json!({ "source": i })).collect();
    let mut material = json!({
        "pbrMetallicRoughness": {
            "metallicFactor": 0.0, "roughnessFactor": 0.9, "baseColorTexture": {"index": 0}
        },
        "extras": {"layers": {"mask": 1, "channels": [0, 1, 1, 1], "tone": ground.tone, "set": [
            {"colour": 2, "detail": 4, "metres": 1.0}, {"colour": 3, "detail": 4, "metres": 1.0}
        ]}}
    });
    if let Some(transform) = &ground.placed {
        material["normalTexture"] =
            json!({"index": 5, "extensions": {"KHR_texture_transform": transform}});
    }
    let (mut file, bytes) = two_squares(json!({
        "extensionsUsed": ["KHR_texture_transform"], "materials": [material, material],
        "textures": sources, "images": images
    }));
    for primitive in 0..2 {
        file["meshes"][0]["primitives"][primitive]["attributes"]["TEXCOORD_1"] = json!(3);
    }
    file["buffers"][0]["uri"] = json!(format!("ground_{name}.bin"));
    write_file(&format!("ground_{name}.bin"), &bytes);
    let path = write_file(&format!("ground_{name}.gltf"), file.to_string().as_bytes());
    path.to_string_lossy().into_owned()
}

fn lit_afterwards() -> RenderConfig {
    let mut config = RenderConfig::default();
    config.surface = Surface::Deferred;
    config
}

/// The model from `away` metres, with the sun shining along `sun`.
fn shoot(
    name: &str,
    ground: &Ground,
    (away, sun): (f32, Vec3),
    config: &RenderConfig,
) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, away), Vec3::ZERO);
    scene.sun(DirectionalLight::new(sun.normalize(), Vec3::ONE).with_intensity(2.0));
    scene
        .doc
        .spawn("Model")
        .mesh_asset(write(name, ground))
        .build();
    scene.shoot(&format!("ground_{name}"), config, 1)
}

/// The channel that is clearly the brightest.
fn main_colour(colour: Vec3) -> &'static str {
    let named = [(colour.x, "red"), (colour.y, "green"), (colour.z, "blue")];
    let is_main = |(light, _): &&(f32, &str)| {
        named
            .iter()
            .filter(|(other, _)| light - other > 0.15)
            .count()
            == 2
    };
    named.iter().find(is_main).map_or("none", |(_, name)| name)
}

/// Criterion 1: the layers are drawn near the camera, and far away the baked maps.
#[test]
fn req_rnd_167_layers_are_drawn_near_and_the_baked_maps_far_away() {
    let look = |name, away| shoot(name, &red(), (away, Vec3::NEG_Z), &lit_afterwards());
    let near = require_gpu!(look("near", 5.0));
    assert_eq!(main_colour(near.color(HALVES[0])), "red");
    let far = look("far", 90.0).expect("there is a GPU");
    let (x, y) = far.pixel(Vec3::ZERO);
    let colour = far
        .image
        .get_pixel(x, y)
        .0
        .map(|part| f32::from(part) / 255.0);
    assert_eq!(
        main_colour(Vec3::new(colour[0], colour[1], colour[2])),
        "blue"
    );
}

/// Criterion 1: surfaces that are lit as they are drawn show the baked maps.
#[test]
fn req_rnd_167_forward_lighting_draws_the_baked_maps() {
    let mut config = lit_afterwards();
    config.surface = Surface::Forward;
    let shot = require_gpu!(shoot("forward", &red(), (5.0, Vec3::NEG_Z), &config));
    assert_eq!(main_colour(shot.color(HALVES[0])), "blue");
}

/// Criterion 2: the mask says how much there is of a layer, and of layers with equal shares the
/// higher one lies on top.
#[test]
fn req_rnd_167_the_mask_and_the_heights_choose_the_layer() {
    let shown = |name, mask, [left, right]: [u8; 2]| {
        let ground = Ground {
            mask,
            colours: [[high(RED, left), high(RED, right)], [high(GREEN, 128); 2]],
            ..red()
        };
        let shot = shoot(name, &ground, (5.0, Vec3::NEG_Z), &lit_afterwards())?;
        Some(HALVES.map(|half| main_colour(shot.color(half))))
    };
    let level = require_gpu!(shown("masked", [0, 255, 0, 0], [128; 2]));
    assert_eq!(level, ["green"; 2]);
    let heights = shown("heights", [128, 127, 0, 0], [255, 0]).expect("there is a GPU");
    assert_eq!(heights, ["red", "green"]);
    // A scan that lies low everywhere keeps its share: only its own hills and hollows count.
    let low = shown("low", [145, 110, 0, 0], [20; 2]).expect("there is a GPU");
    assert_eq!(low, ["red"; 2]);
}

/// Criterion 6: with the tone of the bake, the layers have its colour on average, and their own
/// detail in it.
#[test]
fn req_rnd_167_layers_take_the_tone_of_the_bake_and_keep_their_detail() {
    let halves = |name, first| {
        let ground = Ground {
            colours: [first, [high(GREEN, 128); 2]],
            tone: 1.0,
            ..red()
        };
        let shot = shoot(name, &ground, (5.0, Vec3::NEG_Z), &lit_afterwards())?;
        Some(HALVES.map(|half| shot.color(half)))
    };
    let even = require_gpu!(halves("toned", [[140, 140, 140, 128]; 2]));
    let mut forward = lit_afterwards();
    forward.surface = Surface::Forward;
    let bake = shoot("toned_bake", &red(), (5.0, Vec3::NEG_Z), &forward).expect("a GPU");
    let apart = (even[0] - bake.color(HALVES[0])).abs().max_element();
    assert!(apart < 0.03, "{even:?} for {}", bake.color(HALVES[0]));
    let [dark, light] =
        halves("toned_detail", [[80, 80, 80, 128], [180, 180, 180, 128]]).expect("there is a GPU");
    assert_eq!([dark, light].map(main_colour), ["blue"; 2]);
    assert!(light.z > 1.4 * dark.z, "{dark} and {light}");
    // Half pale stone, half dark earth. Each keeps what it is beside the other, and the two
    // together have the tone of the bake.
    let ground = Ground {
        mask: [128, 127, 0, 0],
        colours: [
            [high([200; 4], 255), high([200; 4], 0)],
            [high([110; 4], 128); 2],
        ],
        tone: 1.0,
        ..red()
    };
    let shot = shoot(
        "toned_apart",
        &ground,
        (5.0, Vec3::NEG_Z),
        &lit_afterwards(),
    );
    let [stone, earth] = HALVES.map(|half| shot.as_ref().expect("there is a GPU").color(half));
    assert!(stone.z > 1.3 * earth.z, "{stone} and {earth}");
}

/// Criterion 3: the normals of a layer lean along the second coordinates, which are metres, also
/// where the baked maps on them are turned, mirrored and repeated.
#[test]
fn req_rnd_167_normals_of_a_layer_lean_as_its_picture_says() {
    let turned =
        json!({"rotation": 0.9, "scale": [0.25, -0.25], "offset": [0.3, 0.7], "texCoord": 1});
    let plain = json!({"texCoord": 1});
    for (name, placed) in [("lean", plain), ("lean_turned", turned)] {
        // Green points up in a picture, and up is up on the squares.
        for (detail, toward) in [([200, 128], Vec3::X), ([128, 200], Vec3::Y)] {
            let ground = Ground {
                detail: [detail[0], detail[1], 230, 255],
                placed: Some(placed.clone()),
                ..red()
            };
            let light = |side: f32| {
                let sun = Vec3::NEG_Z - toward * side;
                let shot = shoot(name, &ground, (5.0, sun), &lit_afterwards())?;
                Some(shot.luma(HALVES[0]))
            };
            let from_there = require_gpu!(light(1.0));
            let from_behind = light(-1.0).expect("there is a GPU");
            assert!(
                from_there > 1.3 * from_behind,
                "{name} {toward}: {from_there} and {from_behind}"
            );
        }
    }
}
