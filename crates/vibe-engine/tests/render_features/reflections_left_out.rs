//! REQ-RND-175: a material can be left out of the reflections of the screen (#1461). Its
//! surface then looks as it does without them, and everything beside it as it does with them.

use crate::common::*;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{
    ClearCoat, DirectionalLight, Material, QualityTier, Reflections, RenderConfig, Smoothing,
    SsrSettings,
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

/// How far the square around a place reaches that pictures are compared in, in pixels.
const REACH: u32 = 30;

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

/// A dark, rough surface under a smooth clear coat.
fn coated(skip_screen_reflections: bool) -> Material {
    Material {
        base_color: Vec3::splat(0.05).extend(1.0),
        roughness: 0.6,
        clearcoat: 1.0,
        clearcoat_roughness: 0.05,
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
            apart(&out, &without, FLOOR, REACH),
            apart(&mirrors, &without, FLOOR, REACH),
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

/// How many pixels of the square around [`FLOOR`] sent a ray that hit something.
fn hits(floor: Material, mut config: RenderConfig, name: &str) -> Option<usize> {
    config.debug.ssr_debug_mode = 1;
    let shot = scene(floor, false).shoot(&format!("reflections_left_out_{name}"), &config, 2)?;
    let (cx, cy) = shot.pixel(FLOOR);
    let square = (cy - REACH..=cy + REACH)
        .flat_map(|y| (cx - REACH..=cx + REACH).map(move |x| (x, y)))
        .filter(|(x, y)| shot.image.get_pixel(*x, *y).0[0] > 0);
    Some(square.count())
}

/// Criterion 7: no ray is searched for a floor that is left out, nor for its coat, also where
/// the limit of roughness is one that no roughness reaches. The highest level searches for all.
/// The final picture does not show it: there a ray that was sent for nothing is not read.
#[test]
fn req_rnd_175_no_ray_is_searched_for_a_material_that_is_left_out() {
    let all = ((2 * REACH + 1) * (2 * REACH + 1)) as usize;
    let of = |tier: QualityTier| on_screen(tier.ssr_settings());
    let no_limit = |roughness_threshold: f32| {
        on_screen(SsrSettings {
            roughness_threshold,
            ..QualityTier::High.ssr_settings()
        })
    };
    let layer = |config: RenderConfig| RenderConfig {
        clear_coat: ClearCoat::Layer,
        ..config
    };
    type Floor = fn(bool) -> Material;
    let cases: [(&str, Floor, RenderConfig, usize); 6] = [
        ("medium", metal, of(QualityTier::Medium), 0),
        ("high", metal, of(QualityTier::High), 0),
        ("limit_2", metal, no_limit(2.0), 0),
        ("limit_3", metal, no_limit(3.0), 0),
        ("coat", coated, layer(of(QualityTier::High)), 0),
        ("ultra", metal, of(QualityTier::Ultra), all),
    ];
    for (name, floor, config, expected) in cases {
        let sent = require_gpu!(hits(floor(false), config.clone(), &format!("hits_{name}")));
        let out = require_gpu!(hits(floor(true), config, &format!("no_hits_{name}")));
        println!("{name}: {sent} hits, {out} when it asks to be left out");
        assert_eq!(sent, all, "{name}: the rays of the floor hit the wall");
        assert_eq!(out, expected, "{name}: it asks to be left out");
    }
}

/// Criterion 1, where the limit of roughness is one that no roughness reaches.
#[test]
fn req_rnd_175_a_limit_that_nothing_reaches_leaves_a_material_out_too() {
    let sky = with(Reflections::SkyOnly);
    let without = require_gpu!(shoot(metal(false), &sky, "limit_sky"));
    for roughness_threshold in [2.0, 3.0] {
        let config = on_screen(SsrSettings {
            roughness_threshold,
            ..QualityTier::High.ssr_settings()
        });
        let name = format!("limit_{roughness_threshold}");
        let out = require_gpu!(shoot(metal(true), &config, &name));
        let left_out = apart(&out, &without, FLOOR, REACH);
        assert!(
            left_out <= 1,
            "{name}: the floor still changes by {left_out}"
        );
    }
}

/// Five strips of smooth metal side by side in front of the glowing wall. The second and the
/// fourth are 2 cm wide, not two pixels, and keep their reflections; the others are as asked.
fn strips(others_are_left_out: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    scene.exposed(4.0);
    let borders = [
        -10.0,
        -STRIP - 0.01,
        -STRIP + 0.01,
        STRIP - 0.01,
        STRIP + 0.01,
        10.0,
    ];
    for (index, sides) in borders.windows(2).enumerate() {
        let material = Material {
            roughness: 0.09,
            ..metal(others_are_left_out && index % 2 == 0)
        };
        let middle = Vec3::new(f32::midpoint(sides[0], sides[1]), -0.05, 0.0);
        scene.cube(middle, Vec3::new(sides[1] - sides[0], 0.1, 20.0), material);
    }
    let wall = Vec3::new(0.0, 2.0, -2.0);
    scene.cube(wall, Vec3::new(20.0, 4.0, 0.1), glowing(Vec3::ONE, 4.0));
    scene
}

/// How far the two narrow strips of [`strips`] are from the middle. They lie as far from it on
/// either side, so one is in an even column of pixels and the other in an odd one.
const STRIP: f32 = 0.03;

/// Where along the strips the pictures are read.
const STRIP_ROWS: [f32; 5] = [0.4, 0.6, 0.8, 1.0, 1.2];

/// Criterion 8: a narrow strip keeps its reflection beside a material that is left out, where
/// one ray stands for four pixels: also where the pixel whose turn it is lies in the other
/// material. And the material between two such strips takes none of their rays.
#[test]
fn req_rnd_175_a_narrow_strip_beside_what_is_left_out_keeps_its_reflection() {
    for (tier, name) in [(QualityTier::Low, "low"), (QualityTier::Medium, "medium")] {
        let config = RenderConfig {
            smoothing: Smoothing::None,
            ..on_screen(tier.ssr_settings())
        };
        let shot = |others: bool, config: &RenderConfig, kind: &str| {
            let name = format!("reflections_left_out_strips_{kind}_{name}");
            strips(others).shoot(&name, config, 2)
        };
        let all = require_gpu!(shot(false, &config, "all"));
        let beside = require_gpu!(shot(true, &config, "beside"));
        let sky = require_gpu!(shot(false, &with(Reflections::SkyOnly), "sky"));
        for z in STRIP_ROWS {
            // The two columns of pixels in the middle, one in each half of a block.
            let (right, row) = beside.pixel(Vec3::new(0.0, 0.0, z));
            for column in [right - 1, right] {
                let of = |shot: &Shot| shot.image.get_pixel(column, row).0[0];
                let (all, between, sky) = (of(&all), of(&beside), of(&sky));
                println!("{name} between, {column} {row}: {all}, {between}, {sky} sky");
                assert!(all > sky + 40, "{name}: it mirrors the wall when it may");
                let apart = between.abs_diff(sky);
                assert!(apart <= 1, "{name} {column} {row}: {between} and {sky}");
            }
        }
        for x in [-STRIP, STRIP] {
            for z in STRIP_ROWS {
                let place = Vec3::new(x, 0.0, z);
                let (column, row) = all.pixel(place);
                let of = |shot: &Shot| i32::from(shot.image.get_pixel(column, row).0[0]);
                let (all, beside, sky) = (of(&all), of(&beside), of(&sky));
                println!("{name} {place}: {all} with all, {beside} beside, {sky} sky");
                assert!(all > sky + 40, "{name}: the strip mirrors the wall");
                assert!(
                    (all - beside).abs() <= 12,
                    "{name} {place}: {all} and {beside}"
                );
            }
        }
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
        apart(&plain, &without, FLOOR, REACH) > 40,
        "the floor mirrors the wall"
    );
    assert_eq!(apart(&asks, &plain, FLOOR, REACH), 0);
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
    let config = |reflections: Reflections| RenderConfig {
        clear_coat: ClearCoat::Layer,
        ..with(reflections)
    };
    let screen = config(Reflections::ScreenSpace(QualityTier::High.ssr_settings()));
    let sky = config(Reflections::SkyOnly);
    let without = require_gpu!(shoot(coated(false), &sky, "coat_sky"));
    let out = require_gpu!(shoot(coated(true), &screen, "coat_out"));
    let mirrors = require_gpu!(shoot(coated(false), &screen, "coat_in"));
    let mirrored = apart(&mirrors, &without, FLOOR, REACH);
    assert!(mirrored > 5, "the coat mirrors the wall: {mirrored}");
    let left_out = apart(&out, &without, FLOOR, REACH);
    assert!(left_out <= 1, "the coat still changes by {left_out}");
}

/// A coated floor that is banked by an angle, with the glowing wall behind it and a sun that
/// stands where the coat mirrors it from [`FLOOR`] into the camera.
fn banked(degrees: f32, skip_screen_reflections: bool) -> TestScene {
    let eye = Vec3::new(0.0, 1.0, 4.0);
    let mut scene = TestScene::new(eye, Vec3::new(0.0, 0.2, 0.0));
    scene.exposed(4.0);
    let bank = Quat::from_rotation_z(degrees.to_radians());
    let floor = scene.doc.spawn_plane().scale(20.0, 1.0, 20.0);
    let floor = floor.position_vec(FLOOR).rotation(bank);
    floor.material(coated(skip_screen_reflections)).build();
    let wall = Vec3::new(0.0, 2.0, -2.0);
    scene.cube(wall, Vec3::new(20.0, 4.0, 0.1), glowing(Vec3::ONE, 4.0));
    let (to_eye, normal) = ((eye - FLOOR).normalize(), bank * Vec3::Y);
    let shines = to_eye - 2.0 * to_eye.dot(normal) * normal;
    scene.sun(DirectionalLight::new(shines, Vec3::ONE).with_intensity(2.0));
    scene
}

/// Criterion 4, under a sun: that a surface is left out is kept beside the normal of its shape,
/// which lights its coat, and takes nothing from it. On a level floor a part of that normal
/// is zero, which hides a loss; so the floor is banked too.
#[test]
fn req_rnd_175_the_highlight_on_a_banked_coat_stays_as_it_is() {
    let config = |reflections: Reflections| RenderConfig {
        clear_coat: ClearCoat::Layer,
        ..with(reflections)
    };
    let screen = config(Reflections::ScreenSpace(QualityTier::High.ssr_settings()));
    let sky = config(Reflections::SkyOnly);
    for degrees in [0.0, 1.0, 5.0] {
        let name = |kind: &str| format!("reflections_left_out_banked_{degrees}_{kind}");
        let without = require_gpu!(banked(degrees, false).shoot(&name("sky"), &sky, 2));
        let out = require_gpu!(banked(degrees, true).shoot(&name("out"), &screen, 2));
        assert!(without.luma(FLOOR) > 0.2, "the coat mirrors the sun");
        let left_out = apart(&out, &without, FLOOR, REACH);
        println!("banked {degrees} degrees: {left_out}");
        assert!(left_out <= 1, "{degrees} degrees: changes by {left_out}");
    }
}

/// A very smooth coat on a floor that is pitched towards the camera or away from it, under a sun
/// that stands where the coat mirrors it from [`FLOOR`] into the camera, and nothing else to
/// mirror.
fn pitched(degrees: f32, intensity: f32, skip_screen_reflections: bool) -> TestScene {
    let eye = Vec3::new(0.0, 1.0, 4.0);
    let mut scene = TestScene::new(eye, Vec3::new(0.0, 0.2, 0.0));
    scene.exposed(4.0);
    let pitch = Quat::from_rotation_x(degrees.to_radians());
    let material = Material {
        clearcoat_roughness: 0.04,
        ..coated(skip_screen_reflections)
    };
    let floor = scene.doc.spawn_plane().scale(20.0, 1.0, 20.0);
    let floor = floor.position_vec(FLOOR).rotation(pitch);
    floor.material(material).build();
    let (to_eye, normal) = ((eye - FLOOR).normalize(), pitch * Vec3::Y);
    let shines = to_eye - 2.0 * to_eye.dot(normal) * normal;
    scene.sun(DirectionalLight::new(shines, Vec3::ONE).with_intensity(intensity));
    scene
}

/// Compares the highlight of [`pitched`] floors that are left out with that of floors in a
/// picture without reflections of the screen, and says how bright each is. `None` without a GPU.
fn highlights(intensity: f32) -> Option<Vec<u8>> {
    let config = |reflections: Reflections| RenderConfig {
        clear_coat: ClearCoat::Layer,
        ..with(reflections)
    };
    let screen = config(Reflections::ScreenSpace(QualityTier::High.ssr_settings()));
    let sky = config(Reflections::SkyOnly);
    let (mut changes, mut brightest) = (Vec::new(), Vec::new());
    for degrees in [-3.0, 0.0, 5.0, 14.0, 17.0, 20.0] {
        let name =
            |kind: &str| format!("reflections_left_out_pitched_{degrees}_{intensity}_{kind}");
        let without = pitched(degrees, intensity, false).shoot(&name("sky"), &sky, 2)?;
        let out = pitched(degrees, intensity, true).shoot(&name("out"), &screen, 2)?;
        let (cx, cy) = without.pixel(FLOOR);
        let around = (cy - 3..=cy + 3).flat_map(|y| (cx - 3..=cx + 3).map(move |x| (x, y)));
        let green = around.map(|(x, y)| without.image.get_pixel(x, y).0[1]);
        brightest.push(green.max().expect("there are pixels"));
        changes.push(apart(&out, &without, FLOOR, REACH));
    }
    println!("turned, a sun of {intensity}: {changes:?}, brightest {brightest:?}");
    assert!(changes.iter().all(|most| *most <= 1), "{changes:?}");
    Some(brightest)
}

/// Criterion 4, where the picture shows the least: the highlight of a very smooth coat that is
/// not cut off at white moves with the last step of the normal. Of a floor that is pitched
/// about one axis alone a part of it is zero, and stays zero.
#[test]
fn req_rnd_175_the_highlight_of_a_smooth_coat_keeps_the_last_step_of_the_normal() {
    let brightest = require_gpu!(highlights(0.0015));
    let is_seen = brightest.iter().all(|most| (60..250).contains(most));
    assert!(is_seen, "seen, and not cut off: {brightest:?}");
}

/// The same under a stronger sun.
#[test]
fn req_rnd_175_the_highlight_of_a_smooth_coat_stays_under_a_stronger_sun() {
    let brightest = require_gpu!(highlights(0.015));
    assert!(brightest.iter().all(|most| *most > 60), "{brightest:?}");
}
