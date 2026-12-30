//! REQ-RND-153: the border of a reflection on the screen is as wide as the cone of the
//! surface's lobe (#1318). A rough floor in front of a bright wall that ends in a straight
//! edge shows the mirror image of that edge as a soft slope, not as a step from one pixel to
//! the next; a mirror keeps it sharp; and a body that stands on the floor does not change
//! the reflection of the floor beside it. The lowest level does without the picture that
//! this takes. Under a clear coat the border follows the roughness of the coat.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    ClearCoat, Material, QualityTier, Reflections, RenderConfig, SsrSettings,
};
use vibe_engine::scene::SceneBuilderExt;

/// The exposure of the camera, in EV100: the wall's mirror image is in the middle of the
/// range of the picture and the floor beside it is dark.
const EXPOSURE: f32 = 4.0;

/// How bright the wall glows.
const GLOW: f32 = 4.0;

/// How far behind the middle of the floor the wall stands, in metres.
const WALL: f32 = -2.0;

/// The place on the floor whose mirror ray meets the wall at the height of the camera.
const SEEN: Vec3 = Vec3::new(0.0, 0.0, 1.0);

/// What stands on the floor.
#[derive(Clone, Copy, PartialEq)]
enum Standing {
    /// A wall that glows on the left of the middle only: its edge is mirrored at the middle.
    HalfWall,
    /// A wall that glows from side to side.
    WholeWall,
    /// The whole wall, and a dark polished body on the floor at the left of the middle.
    WholeWallAndBody,
}

/// A metal floor of `roughness` in front of a wall that glows, with the reflections of a
/// level.
fn floor(roughness: f32, tier: QualityTier, standing: Standing, name: &str) -> Option<Shot> {
    let config = with_reflections(tier.ssr_settings());
    scene(roughness, standing).shoot(&format!("reflection_borders_{name}"), &config, 8)
}

/// A configuration with reflections on the screen.
fn with_reflections(settings: SsrSettings) -> RenderConfig {
    RenderConfig {
        reflections: Reflections::ScreenSpace(settings),
        ..Default::default()
    }
}

/// The scene of [`floor`].
fn scene(roughness: f32, standing: Standing) -> TestScene {
    let metal = Material {
        base_color: Vec3::splat(0.9).extend(1.0),
        metallic: 1.0,
        roughness,
        ..Default::default()
    };
    scene_with(metal, standing)
}

/// A floor of a material in front of a wall that glows.
fn scene_with(floor: Material, standing: Standing) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    scene.exposed(EXPOSURE);
    scene
        .doc
        .spawn_plane()
        .scale(20.0, 1.0, 20.0)
        .material(floor)
        .build();
    let (middle, width) = if standing == Standing::HalfWall {
        (-5.0, 10.0)
    } else {
        (0.0, 20.0)
    };
    let wall = Vec3::new(middle, 2.0, WALL);
    scene.cube(wall, Vec3::new(width, 4.0, 0.1), glowing(Vec3::ONE, GLOW));
    if standing == Standing::WholeWallAndBody {
        let body = Material {
            base_color: Vec3::splat(0.02).extend(1.0),
            metallic: 1.0,
            roughness: 0.2,
            ..Default::default()
        };
        scene.cube(BODY, Vec3::new(0.3, 0.6, 0.3), body);
    }
    scene
}

/// Where the body stands: its middle, 0.3 m wide and deep and 0.6 m high.
const BODY: Vec3 = Vec3::new(-0.6, 0.3, 2.4);

/// The light of a pixel as the camera measured it, from its value in the picture.
fn light(shot: &Shot, x: u32, y: u32) -> f32 {
    let p = shot.image.get_pixel(x, y).0;
    let linear = |code: u8| {
        let c = f32::from(code) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    luma(Vec3::new(linear(p[0]), linear(p[1]), linear(p[2])))
}

/// The light along the row of the picture through [`SEEN`], 80 pixels to each side of it.
fn row(shot: &Shot) -> Vec<f32> {
    let (cx, cy) = shot.pixel(SEEN);
    (cx - 80..=cx + 80).map(|x| light(shot, x, cy)).collect()
}

/// The least that the two sides of a border differ by, for it to be one: a black picture
/// has none.
const A_STEP: f32 = 0.02;

/// A border in a row: over how many pixels the light goes from 10 % to 90 % of its step, and
/// the largest step between two neighbours as a part of the whole. A row without a step
/// from bright to dark, or with a light that is no number, has no border and fails.
fn border(row: &[f32]) -> (usize, f32) {
    assert!(row.iter().all(|light| light.is_finite()), "{row:?}");
    let mean = |part: &[f32]| part.iter().sum::<f32>() / part.len() as f32;
    let (bright, dark) = (mean(&row[..10]), mean(&row[row.len() - 10..]));
    let whole = bright - dark;
    assert!(whole > A_STEP, "the sides of the border differ by {whole}");
    let part = |light: f32| (light - dark) / whole;
    let first_under = |limit: f32| row.iter().position(|light| part(*light) < limit);
    let from = first_under(0.9).expect("the row falls under 90 % of the step");
    let to = first_under(0.1).expect("the row falls under 10 % of the step");
    assert!(
        to >= from,
        "under 10 % at {to}, before under 90 % at {from}"
    );
    let step = row.windows(2).map(|pair| (pair[0] - pair[1]).abs() / whole);
    (to - from, step.fold(0.0, f32::max))
}

/// How wide the cone of a surface of `roughness` is in the picture where the row is, in
/// pixels: twice the length of the ray on the screen times the tangent of the cone's angle.
fn cone_width(shot: &Shot, roughness: f32) -> f32 {
    let (_, from) = shot.pixel(SEEN);
    let (_, to) = shot.pixel(Vec3::new(0.0, 1.0, WALL));
    let alpha = roughness * roughness;
    2.0 * from.abs_diff(to) as f32 * (2.0 * alpha.atan()).tan()
}

/// Criterion 1: on a rough floor the mirror image of the wall's edge is a slope as wide as
/// the cone, at the medium and at the high level.
#[test]
fn req_rnd_153_a_rough_floor_shows_an_edge_as_wide_as_its_cone() {
    for (tier, name) in [(QualityTier::Medium, "medium"), (QualityTier::High, "high")] {
        let name = format!("rough_{name}");
        let shot = require_gpu!(floor(0.4, tier, Standing::HalfWall, &name));
        let (cone, row) = (cone_width(&shot, 0.4), row(&shot));
        let (width, step) = border(&row);
        println!("{name}: cone {cone:.0} px, border {width} px, largest step {step:.3}");
        println!("{name}: {:.3?}", row.iter().step_by(4).collect::<Vec<_>>());
        assert!(
            width as f32 >= 0.5 * cone,
            "{name}: the border is {width} px wide, the cone {cone:.0}"
        );
        assert!(step < 0.12, "{name}: a step of {step:.3} of the whole");
    }
}

/// Criterion 2: a mirror keeps the edge sharp.
#[test]
fn req_rnd_153_a_mirror_keeps_an_edge_sharp() {
    for (tier, name) in [(QualityTier::Medium, "medium"), (QualityTier::High, "high")] {
        let name = format!("mirror_{name}");
        let shot = require_gpu!(floor(0.05, tier, Standing::HalfWall, &name));
        let (width, step) = border(&row(&shot));
        println!("{name}: border {width} px, largest step {step:.3}");
        assert!(width <= 3, "{name}: the border is {width} px wide");
    }
}

/// Criterion 3: the rays that leave a body are not mixed into the reflection of the floor
/// that it stands on. Beside the outline of the body, where no ray of the floor meets it and
/// its mirror image is out of reach, the floor is as it is without the body.
#[test]
fn req_rnd_153_a_body_does_not_change_the_floor_beside_it() {
    let with = require_gpu!(floor(
        0.4,
        QualityTier::Medium,
        Standing::WholeWallAndBody,
        "body"
    ));
    let without = require_gpu!(floor(
        0.4,
        QualityTier::Medium,
        Standing::WholeWall,
        "no_body"
    ));
    // The corner of the outline that is nearest to the middle of the picture is the back of
    // the body's top on its right side. The row just under it shows floor that lies more
    // than two metres behind the body: no ray of the floor there meets the body, its mirror
    // image is 90 pixels lower, and the rays hit the wall 30 pixels above the body, farther
    // than the light at a hit is spread.
    let (edge, top) = with.pixel(BODY + Vec3::new(0.15, 0.3, -0.15));
    let y = top + 6;
    let differs = |x: u32, y: u32| {
        let (a, b) = (light(&with, x, y), light(&without, x, y));
        // The floor mirrors the wall there: a black picture would pass a comparison.
        assert!(a.is_finite() && b > A_STEP, "({x}, {y}): {a} against {b}");
        (a - b).abs() / b
    };
    let beside: Vec<f32> = (edge + 4..edge + 44).map(|x| differs(x, y)).collect();
    let worst = beside.iter().copied().fold(0.0, f32::max);
    println!(
        "beside the outline, row {y} from column {}: {worst:.3} at most",
        edge + 4
    );
    println!("{:.3?}", beside.iter().step_by(3).collect::<Vec<_>>());
    assert!(
        worst < 0.05,
        "the floor beside the body differs by {worst:.3}"
    );
}

/// Criterion 5: the lowest level draws no picture of the reflection. With the picture, the
/// same settings draw its first size and each smaller one.
#[test]
fn req_rnd_153_the_lowest_level_draws_no_picture_of_the_reflection() {
    let draws = |settings: SsrSettings| {
        let scene = scene(0.1, Standing::WholeWall);
        let mut renderer = scene.renderer(&with_reflections(settings))?;
        renderer.run(2).expect("frames should render");
        Some(renderer.frame_counts().draw_calls)
    };
    let low = QualityTier::Low.ssr_settings();
    assert!(!low.cone_borders);
    assert!((low.roughness_threshold - 0.15).abs() < 1e-6);
    let without = require_gpu!(draws(low));
    let with = require_gpu!(draws(SsrSettings {
        cone_borders: true,
        ..low
    }));
    println!("draws of a frame: {without} at the lowest level, {with} with the picture");
    // The first size and its five smaller ones, for the 240 by 135 rays of this picture.
    assert_eq!(with, without + 6);
}

/// Two metal balls on a rough metal floor, between two lamps that glow.
fn balls(reflections: Reflections, name: &str) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.4, 4.5), Vec3::new(0.0, 0.7, 0.0));
    scene.exposed(EXPOSURE);
    let metal = |roughness: f32| Material {
        base_color: Vec3::splat(0.9).extend(1.0),
        metallic: 1.0,
        roughness,
        ..Default::default()
    };
    scene
        .doc
        .spawn_plane()
        .scale(20.0, 1.0, 20.0)
        .material(metal(0.35))
        .build();
    scene.sphere(BALL.0, 2.0 * BALL.1, metal(0.3));
    scene.sphere(Vec3::new(1.3, 0.5, 0.8), 1.0, metal(0.2));
    let orange = glowing(Vec3::new(1.0, 0.6, 0.3), GLOW);
    scene.cube(
        Vec3::new(0.2, 0.9, -0.6),
        Vec3::new(0.25, 1.8, 0.25),
        orange,
    );
    let blue = glowing(Vec3::new(0.3, 0.6, 1.0), GLOW);
    scene.cube(Vec3::new(2.4, 0.3, -0.5), Vec3::new(0.6, 0.6, 0.6), blue);
    let config = RenderConfig {
        reflections,
        ..Default::default()
    };
    scene.shoot(&format!("reflection_borders_{name}"), &config, 8)
}

/// The larger ball of [`balls`]: its middle and its radius.
const BALL: (Vec3, f32) = (Vec3::new(-1.2, 0.8, 0.0), 0.8);

/// The pixels of the part of the larger ball that faces the orange lamp, inside its outline
/// and beside the glint of the sun.
fn facing_the_lamp(shot: &Shot) -> Vec<(u32, u32)> {
    let (cx, cy) = shot.pixel(BALL.0);
    let (rim, _) = shot.pixel(BALL.0 + Vec3::X * BALL.1);
    let radius = (rim - cx) as i32 - 3;
    let rows = (-radius..radius).flat_map(|dy| {
        let reach = f64::from(radius * radius - dy * dy).sqrt() as u32;
        let y = (cy as i32 + dy) as u32;
        (cx + reach * 3 / 5..cx + reach).map(move |x| (x, y))
    });
    rows.collect()
}

/// The largest step of light between two neighbours, in a row or in a column, on the part
/// of the ball that faces the lamp, and the mean light of that part.
fn steps_on_the_ball(shot: &Shot) -> (f32, f32) {
    let part = facing_the_lamp(shot);
    let (mut largest, mut sum) = (0.0_f32, 0.0);
    for &(x, y) in &part {
        let here = light(shot, x, y);
        let (beside, under) = (light(shot, x + 1, y), light(shot, x, y + 1));
        assert!(here.is_finite() && beside.is_finite() && under.is_finite());
        largest = largest.max((beside - here).abs()).max((under - here).abs());
        sum += here;
    }
    (largest, sum / part.len() as f32)
}

/// Criterion 7: on a curved surface the rays of neighbours go apart, some hit a lamp and
/// some miss. The image of the lamp is a soft patch and not torn pieces, and it is still
/// there: most of the light that the lamp gives the ball without the picture.
#[test]
fn req_rnd_153_a_ball_shows_a_lamp_without_torn_edges() {
    let medium = QualityTier::Medium.ssr_settings();
    let sharp = Reflections::ScreenSpace(SsrSettings {
        cone_borders: false,
        ..medium
    });
    let (_, sky) = steps_on_the_ball(&require_gpu!(balls(Reflections::SkyOnly, "balls_sky")));
    let (torn, plain) = steps_on_the_ball(&require_gpu!(balls(sharp, "balls_sharp")));
    let soft = require_gpu!(balls(Reflections::ScreenSpace(medium), "balls"));
    let (soft, kept) = steps_on_the_ball(&soft);
    println!("the largest step on the ball: {soft:.4} with the picture, {torn:.4} without");
    let (given, before) = (kept - sky, plain - sky);
    println!("the lamp gives the ball {given:.5} with the picture, {before:.5} without");
    assert!(torn > 0.01, "without the picture the image is torn: {torn}");
    assert!(soft < 0.25 * torn, "{soft} against {torn}");
    // The mean is over the whole part, most of which the lamp does not reach.
    assert!(before > 0.0005, "the lamp gives the ball {before}");
    assert!(given > 0.5 * before, "{given} of {before}");
}

/// Criterion 10: under a clear coat the reflections on the screen serve the coat, and the
/// border is as wide as the coat's cone: soft under a rough coat over a polished surface,
/// sharp under a smooth coat over a rough one. A coat mirrors more the flatter it is
/// looked at, so its image is not even along a row, and the width from 10 % to 90 % says
/// little about a sharp border: there the one largest step is asked for.
#[test]
fn req_rnd_153_the_border_follows_the_coat() {
    let coated = |surface: f32, coat: f32| Material {
        base_color: Vec3::ZERO.extend(1.0),
        metallic: 0.0,
        roughness: surface,
        clearcoat: 1.0,
        clearcoat_roughness: coat,
        ..Default::default()
    };
    let config = RenderConfig {
        clear_coat: ClearCoat::Layer,
        ..with_reflections(QualityTier::Medium.ssr_settings())
    };
    let shoot = |material: Material, name: &str| {
        let mut scene = scene_with(material, Standing::HalfWall);
        // A coat reflects a fifth of what the metal of the other tests does.
        scene.exposed(EXPOSURE - 2.0);
        scene.shoot(&format!("reflection_borders_{name}"), &config, 8)
    };
    let rough_coat = require_gpu!(shoot(coated(0.05, 0.4), "rough_coat"));
    let (cone, (width, step)) = (cone_width(&rough_coat, 0.4), border(&row(&rough_coat)));
    println!("a rough coat: cone {cone:.0} px, border {width} px, largest step {step:.3}");
    assert!(
        width as f32 >= 0.5 * cone,
        "{width} px against a cone of {cone:.0}"
    );
    assert!(step < 0.12, "a step of {step:.3} of the whole");
    let smooth_coat = require_gpu!(shoot(coated(0.4, 0.05), "smooth_coat"));
    let (_, step) = border(&row(&smooth_coat));
    println!("a smooth coat: largest step {step:.3}");
    assert!(step > 0.4, "the largest step is {step:.3} of the whole");
}

/// The red light of a metal floor of roughness 0.4 close to its seam with one of `beside`, which
/// lies under a wall that glows.
fn beside_the_seam(beside: f32) -> Option<f32> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    scene.exposed(EXPOSURE);
    for (x, roughness) in [(-5.0, 0.4), (5.0, beside)] {
        let half = scene.doc.spawn_plane().position(x, 0.0, 0.0);
        let metal = Material {
            base_color: Vec3::splat(0.9).extend(1.0),
            metallic: 1.0,
            roughness,
            ..Default::default()
        };
        half.scale(10.0, 1.0, 20.0).material(metal).build();
    }
    let wall = Vec3::new(5.0, 2.0, WALL);
    scene.cube(wall, Vec3::new(10.0, 4.0, 0.1), glowing(Vec3::ONE, GLOW));
    let config = with_reflections(QualityTier::High.ssr_settings());
    let picture = scene.renderer(&config)?.render_hdr(8).expect("a picture");
    let light = picture.get_pixel(WIDTH / 2 - 1, 164).0[0];
    assert!(light.is_finite());
    Some(light)
}

// A floor at the limit of the rays, 0.6 at this level, has no reflection of its own any more. Its
// rays still count for the smoother floor beside it, whose cone reaches over the seam.
#[test]
fn req_rnd_153_a_floor_at_the_limit_lends_its_rays_to_the_one_beside_it() {
    let below = require_gpu!(beside_the_seam(0.59));
    let at = beside_the_seam(0.6).expect("same GPU");
    let above = beside_the_seam(0.61).expect("same GPU");
    println!("beside a floor of 0.59 {below:.4}, of 0.6 {at:.4}, of 0.61 {above:.4}");
    assert!(
        (at / below - 1.0).abs() < 0.1,
        "the rays at the limit are lost"
    );
    assert!(above < 0.5 * below, "nothing comes over the seam");
}
