//! How exact the ground is in the picture: under a surface that lies a little over it far
//! from the eye, and with heights in whole steps under a low sun (REQ-RND-161).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{DirectionalLight, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;
use vibe_engine::Terrain;

use super::folder::Ground;
use super::{level, GREY};
use crate::common::{glowing, luma, require_gpu, sun_light, Shot, TestScene};

/// Ground 288 m along x and 64 m along z, with fine posts over its first 64 m.
fn long_ground(height: fn(f32, f32) -> f32) -> Ground {
    Ground {
        fine: Ground::tiles(0..8, 0..8),
        wide: Ground::tiles(0..9, 0..2),
        height,
        colour: GREY,
        road: None,
    }
}

/// A scene with the terrain of a folder and nothing else.
fn on_ground(eye: Vec3, target: Vec3, folder: &str) -> TestScene {
    let mut scene = TestScene::new(eye, target);
    let terrain = Terrain::new(folder);
    let ground = scene.doc.spawn("Ground");
    ground.component("Terrain", &terrain).build();
    scene
}

/// A strip that glows, 270 m long and 4 m wide, along x at a height. It ends before the
/// ground does.
fn strip(scene: &mut TestScene, height: f32, z: f32, colour: Vec3) {
    let plane = scene.doc.spawn_plane().position(145.0, height, z);
    let plane = plane.scale(270.0, 1.0, 4.0);
    plane.material(glowing(colour, 4.0)).build();
}

/// The colour of the one pixel that shows a place.
fn at(shot: &Shot, world: Vec3) -> Vec3 {
    let (x, y) = shot.pixel(world);
    let [red, green, blue, _] = shot.image.get_pixel(x, y).0;
    Vec3::new(f32::from(red), f32::from(green), f32::from(blue)) / 255.0
}

/// The gap between the ground and a surface over or under it, in metres.
const GAP: f32 = 0.01;
/// The middle of the green strip over the ground and of the red one under it, along z.
const OVER: f32 = 29.0;
const UNDER: f32 = 35.0;
/// The height over the ground up to which an eye that looks down tells the two apart.
const CLEAN_FROM_ABOVE: f32 = 60.0;

/// The places along the strips, of `places`, at which the picture shows the wrong surface:
/// ground where the green strip lies over it, or the red strip that lies under it.
fn wrong(shot: &Shot, places: impl Iterator<Item = f32>) -> Vec<String> {
    let mut wrong = Vec::new();
    for x in places {
        let green = at(shot, Vec3::new(x, 5.0 + GAP, OVER));
        if green.y < 2.0 * green.x.max(green.z) {
            wrong.push(format!("at {x} m the ground shows through: {green}"));
        }
        let grey = at(shot, Vec3::new(x, 5.0, UNDER));
        if grey.x > 1.3 * grey.y {
            wrong.push(format!("at {x} m the strip under the ground shows: {grey}"));
        }
    }
    wrong
}

/// The pixels of a picture that show the red strip, and the pixels that are missing in
/// the rows of the green one: seen from above the strip fills each of its rows of the
/// picture to the same width, so a row with less shows the ground through it.
fn strips(shot: &Shot) -> (usize, usize) {
    let mut red = 0;
    let mut rows = Vec::new();
    for row in shot.image.rows() {
        let mut green = 0;
        for pixel in row {
            let [r, g, b, _] = pixel.0.map(f32::from);
            green += usize::from(g > 2.0 * r.max(b) && g > 60.0);
            red += usize::from(r > 2.0 * g.max(b) && r > 60.0);
        }
        rows.push(green);
    }
    let widest = rows.iter().copied().max().unwrap_or(0);
    assert!(widest > 100, "the green strip is in the picture: {widest}");
    let holes = rows.iter().filter(|&&row| row > 0).map(|row| widest - row);
    (holes.sum(), red)
}

/// The holes in the green strip and the red pixels from an eye, with the strips `gap` over
/// and under level ground at 5 m.
fn strips_from(
    folder: &str,
    (eye, target): (Vec3, Vec3),
    gap: f32,
    name: &str,
) -> Option<(usize, usize)> {
    let mut scene = on_ground(eye, target, folder);
    scene.sun(sun_light());
    strip(&mut scene, 5.0 + gap, OVER, Vec3::Y);
    strip(&mut scene, 5.0 - gap, UNDER, Vec3::X);
    let shot = scene.shoot(name, &RenderConfig::default(), 2)?;
    Some(strips(&shot))
}

// REQ-RND-161, criterion 5
#[test]
fn req_rnd_161_a_surface_10_mm_over_the_ground_hides_it_from_a_seat_out_to_260_m() {
    let folder = long_ground(level).write("gap");
    let eye = Vec3::new(4.0, 6.2, 32.0);
    let mut scene = on_ground(eye, Vec3::new(280.0, 5.0, 32.0), &folder);
    scene.sun(sun_light());
    strip(&mut scene, 5.0 + GAP, OVER, Vec3::Y);
    strip(&mut scene, 5.0 - GAP, UNDER, Vec3::X);
    let shot = require_gpu!(scene.shoot("terrain_gap_seat", &RenderConfig::default(), 2));
    let places = [20.0, 40.0, 65.0, 100.0, 130.0, 180.0, 230.0, 260.0];
    let wrong_places = wrong(&shot, places.into_iter());
    assert!(wrong_places.is_empty(), "{wrong_places:#?}");
    // From above the two lie closer along the line of sight than from a seat, and the depth
    // of the picture has coarser steps the further away they are. Against the same strips
    // half a metre over and under the ground, which no depth confuses:
    for up in [30.0_f32, 60.0, 120.0, 240.0] {
        let view = (
            Vec3::new(150.0, 5.0 + up, 12.0),
            Vec3::new(150.0, 5.0, 32.0),
        );
        let name = format!("terrain_gap_above_{up}");
        let near = require_gpu!(strips_from(&folder, view, GAP, &name));
        let apart = require_gpu!(strips_from(&folder, view, 0.5, &format!("{name}_apart")));
        println!(
            "MEASURED from {up} m above: at 10 mm {} holes and {} red pixels, at 0.5 m {} and {}",
            near.0, near.1, apart.0, apart.1
        );
        assert_eq!(apart, (0, 0), "from {up} m: the strips half a metre off");
        if up <= CLEAN_FROM_ABOVE {
            assert_eq!(
                near,
                (0, 0),
                "from {up} m: holes in the strip, pixels of the other"
            );
        }
    }
}

/// Smooth ground: a gentle slope with a swell of 0.4 m.
fn smooth(x: f32, z: f32) -> f32 {
    5.0 + 0.0037 * x + 0.0021 * z + 0.4 * (x / 23.0).sin() * (z / 31.0).cos()
}

/// The difference of brightness that 999 of 1000 pixels stay under: two steps of a picture
/// of 8 bits at a middle grey.
const BANDS: f32 = 0.016;

/// The same in steps of 6 mm. With posts 0.5 m apart that is as coarse against the posts
/// as a code of 3 mm with posts 0.25 m apart.
fn in_steps(x: f32, z: f32) -> f32 {
    (smooth(x, z) / 0.006).round() * 0.006
}

/// How far the brightness of two pictures of ground differs, as parts of the brightness of
/// the second, over the pixels that show lit ground in both: the difference that 999 of
/// 1000 pixels stay under, and the mean.
fn bands(steps: &Shot, exact: &Shot) -> (f32, f32) {
    let of = |p: &image::Rgba<u8>| {
        luma(Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2])) / 255.0)
    };
    let pairs = steps.image.pixels().zip(exact.image.pixels());
    let pairs = pairs
        .map(|(a, b)| (of(a), of(b)))
        .filter(|pair| pair.1 >= 0.05);
    let mut parts: Vec<f32> = pairs.map(|(a, b)| (a - b).abs() / b).collect();
    assert!(
        parts.len() > 10_000,
        "ground in the picture: {}",
        parts.len()
    );
    parts.sort_by(f32::total_cmp);
    let mean = parts.iter().sum::<f32>() / parts.len() as f32;
    (parts[parts.len() * 999 / 1000], mean)
}

// REQ-RND-161, criterion 6
#[test]
fn req_rnd_161_heights_in_whole_steps_leave_no_bands_under_a_sun_of_13_degrees() {
    let ground = |height| Ground {
        fine: Ground::tiles(0..8, 0..8),
        wide: Ground::tiles(0..2, 0..2),
        height,
        colour: GREY,
        road: None,
    };
    let steps = ground(in_steps).write("steps");
    let exact = ground(smooth).write("no-steps");
    // The sun 13 degrees over the horizon, along the slope.
    let to = Vec3::new(-0.9744, -0.2250, 0.0);
    let sun = DirectionalLight::new(to, Vec3::ONE).with_intensity(4.0);
    let eyes = [
        (
            "seat",
            Vec3::new(8.0, 6.3, 32.0),
            Vec3::new(60.0, 5.0, 32.0),
        ),
        (
            "above",
            Vec3::new(32.0, 45.0, 4.0),
            Vec3::new(32.0, 5.0, 32.0),
        ),
    ];
    for (name, eye, target) in eyes {
        let shoot = |folder: &str, kind: &str| {
            let mut scene = on_ground(eye, target, folder);
            scene.sun(sun.clone());
            let name = format!("terrain_bands_{name}_{kind}");
            scene.shoot(&name, &RenderConfig::default(), 2)
        };
        let in_steps = require_gpu!(shoot(&steps, "steps"));
        let exact = require_gpu!(shoot(&exact, "exact"));
        let (most, mean) = bands(&in_steps, &exact);
        println!("MEASURED bands from the {name}: 999 of 1000 under {most:.4}, mean {mean:.5}");
        assert!(most < BANDS, "from the {name}: {most}, mean {mean}");
    }
}
