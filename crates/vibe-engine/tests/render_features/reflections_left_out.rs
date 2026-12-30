//! REQ-RND-175: a material can be left out of the reflections of the screen (#1461). Its
//! surface then looks as it does without them, and everything beside it as it does with them.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    ClearCoat, Material, QualityTier, Reflections, RenderConfig, SsrSettings,
};
use vibe_engine::scene::SceneBuilderExt;

/// The levels that leave out the materials that ask for it, and send rays from a floor of the
/// roughness of [`metal`].
const LEVELS: [(QualityTier, &str); 2] =
    [(QualityTier::Medium, "medium"), (QualityTier::High, "high")];

/// The middle of the red cube, which stands on the floor and is 0.6 m wide.
const CUBE: Vec3 = Vec3::new(1.2, 0.3, -0.4);

/// The place on the floor where the camera sees the middle of the cube's front mirrored: the
/// camera is 1 m high and the middle 0.3 m, so it is 1 / 1.3 of the way to it.
const IMAGE: Vec3 = Vec3::new(1.2 / 1.3, 0.0, 4.0 - 4.1 / 1.3);

/// A place on the floor that mirrors the glowing wall.
const FLOOR: Vec3 = Vec3::new(-1.0, 0.0, 1.0);

fn on_screen(settings: SsrSettings) -> RenderConfig {
    with(Reflections::ScreenSpace(settings))
}

fn with(reflections: Reflections) -> RenderConfig {
    RenderConfig {
        reflections,
        ..Default::default()
    }
}

fn metal(skip_screen_reflections: bool) -> Material {
    Material {
        base_color: Vec3::splat(0.9).extend(1.0),
        metallic: 1.0,
        roughness: 0.2,
        skip_screen_reflections,
        ..Default::default()
    }
}

/// A floor in front of a wall that glows, and a red cube that glows on the floor.
fn scene(floor: Material, cube_is_left_out: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    scene.exposed(4.0);
    let plane = scene.doc.spawn_plane().scale(20.0, 1.0, 20.0);
    plane.material(floor).build();
    let wall = Vec3::new(0.0, 2.0, -2.0);
    scene.cube(wall, Vec3::new(20.0, 4.0, 0.1), glowing(Vec3::ONE, 4.0));
    let red = Material {
        skip_screen_reflections: cube_is_left_out,
        ..glowing(Vec3::X, 8.0)
    };
    scene.cube(CUBE, Vec3::splat(0.6), red);
    scene
}

fn shoot(floor: Material, config: &RenderConfig, name: &str) -> Option<Shot> {
    scene(floor, false).shoot(&format!("reflections_left_out_{name}"), config, 8)
}

/// The largest difference of a channel between two pictures, in steps of 255, in the columns
/// and rows around a place.
fn apart(a: &Shot, b: &Shot, place: Vec3, reach: u32) -> u8 {
    let (cx, cy) = a.pixel(place);
    let pixels =
        (cy - reach..=cy + reach).flat_map(|y| (cx - reach..=cx + reach).map(move |x| (x, y)));
    let of_pixel = |(x, y): (u32, u32)| {
        let (p, q) = (a.image.get_pixel(x, y).0, b.image.get_pixel(x, y).0);
        (0..3).map(|i| p[i].abs_diff(q[i])).max().unwrap_or(0)
    };
    pixels.map(of_pixel).max().expect("there are pixels")
}

/// Criterion 1: a floor that is left out looks as it does without reflections of the screen,
/// and one that is not mirrors the wall.
#[test]
fn req_rnd_175_a_material_that_is_left_out_looks_as_without_the_screen() {
    for (tier, name) in LEVELS {
        let config = on_screen(tier.ssr_settings());
        let sky = with(Reflections::SkyOnly);
        let without = require_gpu!(shoot(metal(false), &sky, &format!("sky_{name}")));
        let out = require_gpu!(shoot(metal(true), &config, &format!("out_{name}")));
        let mirrors = require_gpu!(shoot(metal(false), &config, &format!("in_{name}")));
        let (left_out, mirrored) = (
            apart(&out, &without, FLOOR, 30),
            apart(&mirrors, &without, FLOOR, 30),
        );
        println!("{name}: {left_out} left out, {mirrored} with its rays");
        assert!(
            mirrored > 40,
            "{name}: the floor mirrors the wall: {mirrored}"
        );
        assert!(
            left_out <= 1,
            "{name}: the floor still changes by {left_out}"
        );
    }
}

/// Criterion 2: the highest level sends rays from every material.
#[test]
fn req_rnd_175_the_highest_level_leaves_nothing_out() {
    let config = on_screen(QualityTier::Ultra.ssr_settings());
    let asks = require_gpu!(shoot(metal(true), &config, "ultra_asks"));
    let plain = require_gpu!(shoot(metal(false), &config, "ultra_plain"));
    let sky = with(Reflections::SkyOnly);
    let without = require_gpu!(shoot(metal(false), &sky, "ultra_sky"));
    assert!(
        apart(&plain, &without, FLOOR, 30) > 40,
        "the floor mirrors the wall"
    );
    assert_eq!(apart(&asks, &plain, FLOOR, 30), 0);
}

/// Criterion 3: another surface still mirrors a body that is left out.
#[test]
fn req_rnd_175_a_body_that_is_left_out_is_still_mirrored() {
    for (tier, name) in LEVELS {
        let config = on_screen(tier.ssr_settings());
        let draw = |is_left_out: bool| {
            let name = format!("reflections_left_out_body_{is_left_out}_{name}");
            scene(metal(false), is_left_out).shoot(&name, &config, 8)
        };
        let (out, plain) = (require_gpu!(draw(true)), require_gpu!(draw(false)));
        // Before the front of the cube the floor shows its mirror image.
        let image = Vec3::new(CUBE.x, 0.0, 0.3);
        let [r, g, b, _] = plain
            .image
            .get_pixel(plain.pixel(image).0, plain.pixel(image).1)
            .0;
        println!("{name}: the mirror image is {r} {g} {b}");
        assert!(r > 60 && r > 2 * g, "{name}: the image of the cube is red");
        assert!(
            apart(&out, &plain, IMAGE, 6) <= 1,
            "{name}: it is as before"
        );
    }
}

/// Criterion 4: under a clear coat, the coat is left out with its surface.
#[test]
fn req_rnd_175_the_coat_of_a_material_is_left_out_with_it() {
    let coated = |skip_screen_reflections: bool| Material {
        base_color: Vec3::splat(0.05).extend(1.0),
        roughness: 0.6,
        clearcoat: 1.0,
        clearcoat_roughness: 0.05,
        skip_screen_reflections,
        ..Default::default()
    };
    let config = |reflections: Reflections| RenderConfig {
        clear_coat: ClearCoat::Layer,
        ..with(reflections)
    };
    let screen = config(Reflections::ScreenSpace(QualityTier::High.ssr_settings()));
    let sky = config(Reflections::SkyOnly);
    let without = require_gpu!(shoot(coated(false), &sky, "coat_sky"));
    let out = require_gpu!(shoot(coated(true), &screen, "coat_out"));
    let mirrors = require_gpu!(shoot(coated(false), &screen, "coat_in"));
    let mirrored = apart(&mirrors, &without, FLOOR, 30);
    assert!(mirrored > 5, "the coat mirrors the wall: {mirrored}");
    let left_out = apart(&out, &without, FLOOR, 30);
    assert!(left_out <= 1, "the coat still changes by {left_out}");
}
