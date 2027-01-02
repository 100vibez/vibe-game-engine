//! Ground from a grid of heights in the picture (REQ-RND-161): without a gap where its
//! pieces, its tiles and its spacings meet, at the heights of its posts, lit and shadowed
//! as a surface of its colour, and cut out under a road.

mod crest;
mod ends;
mod folder;
mod kept_sun;
mod levels;
mod posts;
mod precision;
mod same_spacing;
mod tool_depth;
mod two_spacings;

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{DirectionalLight, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;
use vibe_engine::Terrain;

use crate::common::{cast_shadows, glowing, luma, matte, require_gpu, sun_light, Shot, TestScene};
use folder::Ground;

/// The colour of the ground in these tests, and the same in linear light.
const GREY: [u8; 3] = [128, 128, 128];
const GREY_LINEAR: f32 = 0.2158;

/// Wide tiles over 128 m by 128 m, and fine tiles over the part of it from 0 m to 64 m
/// along x and from 32 m to 96 m along z: the fine posts end inside the ground on three
/// sides.
fn ground(height: fn(f32, f32) -> f32) -> Ground {
    Ground {
        fine: Ground::tiles(0..8, 4..12),
        wide: Ground::tiles(0..4, 0..4),
        height,
        colour: GREY,
        road: None,
    }
}

/// A height for each fine post with no order in it, from 4 m to 5 m: where two pieces
/// did not have the same posts along their border, the gap would be wide.
fn rough(x: f32, z: f32) -> f32 {
    let (i, j) = ((x * 2.0).round() as i32, (z * 2.0).round() as i32);
    let mixed = (i.wrapping_mul(73_856_093) ^ j.wrapping_mul(19_349_663)) as u32;
    4.0 + (mixed.wrapping_mul(2_654_435_761) >> 16) as f32 / 65_536.0
}

fn level(_: f32, _: f32) -> f32 {
    5.0
}

/// Level ground at 5 m with a ridge of 4 m along z at x = 40 m, 6 m wide.
fn ridge(x: f32, _: f32) -> f32 {
    let across = ((x - 40.0) / 3.0).clamp(-1.0, 1.0);
    5.0 + 4.0 * (0.5 + 0.5 * (across * std::f32::consts::PI).cos())
}

/// A scene with the terrain of a folder and, far under it, a plane that glows red: what
/// shows red is a place without ground.
fn scene(eye: Vec3, target: Vec3, folder: &str) -> TestScene {
    let mut scene = TestScene::new(eye, target);
    let terrain = Terrain::new(folder);
    scene
        .doc
        .spawn("Ground")
        .component("Terrain", &terrain)
        .build();
    scene
        .doc
        .spawn_plane()
        .position(64.0, -3.0, 64.0)
        .scale(900.0, 1.0, 900.0)
        .material(glowing(Vec3::X, 4.0))
        .build();
    scene.sun(sun_light().with_shadows(true));
    scene
}

/// The pixels that show the red plane.
fn reds(shot: &Shot) -> usize {
    let red = |pixel: &image::Rgba<u8>| pixel.0[0] > 150 && pixel.0[1] < 90 && pixel.0[2] < 90;
    shot.image.pixels().filter(|pixel| red(pixel)).count()
}

/// The name, the eye and the target of views onto the ground: eyes over the fine posts, over
/// their end on each side from both sides, over a corner of four wide tiles, over wide posts
/// only, and high up. Each looks down so steeply that the picture ends inside the ground.
fn views_down() -> [(&'static str, Vec3, Vec3); 9] {
    [
        (
            "fine",
            Vec3::new(20.0, 11.0, 60.0),
            Vec3::new(24.0, 4.5, 63.0),
        ),
        (
            "end-x",
            Vec3::new(61.0, 10.0, 64.0),
            Vec3::new(65.0, 4.5, 65.0),
        ),
        (
            "end-x-back",
            Vec3::new(67.0, 10.0, 70.0),
            Vec3::new(63.0, 4.5, 68.0),
        ),
        (
            "end-z",
            Vec3::new(30.0, 10.0, 34.5),
            Vec3::new(31.0, 4.5, 30.5),
        ),
        (
            "end-z-back",
            Vec3::new(40.0, 10.0, 93.0),
            Vec3::new(38.0, 4.5, 97.0),
        ),
        (
            "corner",
            Vec3::new(62.5, 9.0, 94.0),
            Vec3::new(65.0, 4.5, 97.0),
        ),
        (
            "wide",
            Vec3::new(96.0, 12.0, 30.0),
            Vec3::new(99.0, 4.5, 33.0),
        ),
        (
            "high",
            Vec3::new(40.0, 34.0, 64.0),
            Vec3::new(43.0, 4.5, 66.0),
        ),
        (
            "high-wide",
            Vec3::new(88.0, 30.0, 70.0),
            Vec3::new(86.0, 4.5, 67.0),
        ),
    ]
}

#[test]
fn req_rnd_161_the_ground_has_no_gap_where_its_pieces_tiles_and_spacings_meet() {
    let folder = ground(rough).write("rough");
    for (name, eye, target) in views_down() {
        let scene = scene(eye, target, &folder);
        let name = format!("terrain_gaps_{name}");
        let shot = require_gpu!(scene.shoot(&name, &RenderConfig::default(), 2));
        assert_eq!(reds(&shot), 0, "{name}: ground everywhere");
    }
    // The plane is seen where the ground ends, so a gap would be seen too.
    let beside = scene(
        Vec3::new(120.0, 10.0, 64.0),
        Vec3::new(132.0, 4.5, 64.0),
        &folder,
    );
    let shot = require_gpu!(beside.shoot("terrain_gaps_beside", &RenderConfig::default(), 2));
    assert!(
        reds(&shot) > 10_000,
        "the plane under the ground: {}",
        reds(&shot)
    );
}

#[test]
fn req_rnd_161_the_ground_is_drawn_at_the_heights_of_its_posts() {
    fn rolling(x: f32, z: f32) -> f32 {
        5.0 + 1.5 * (x / 7.0).sin() * (z / 9.0).cos()
    }
    let folder = ground(rolling).write("rolling");
    let eye = Vec3::new(20.0, 13.0, 50.0);
    let mut scene = scene(eye, Vec3::new(24.0, 5.0, 54.0), &folder);
    // A cube whose top is a little over the ground at a post is seen, one whose top is as
    // much under it is not: near the eye at fine posts by 40 mm, further at wide posts by
    // 150 mm.
    let near = [[23.0, 53.0], [24.0, 54.0], [25.0, 55.0], [22.0, 55.0]];
    let far = [[28.0, 58.0], [30.0, 60.0], [28.0, 60.0], [30.0, 58.0]];
    let marks = near.map(|at| (at, 0.2, 0.04));
    let marks: Vec<_> = marks
        .into_iter()
        .chain(far.map(|at| (at, 0.6, 0.15)))
        .collect();
    let top = |[x, z]: [f32; 2], over: f32| Vec3::new(x, rolling(x, z) + over, z);
    for (index, (at, size, over)) in marks.iter().copied().enumerate() {
        // Every second one is under the ground.
        let over = if index % 2 == 0 { over } else { -over };
        let middle = top(at, over) - Vec3::Y * size / 2.0;
        scene.cube(middle, Vec3::splat(size), glowing(Vec3::Z, 4.0));
    }
    let shot = require_gpu!(scene.shoot("terrain_heights", &RenderConfig::default(), 2));
    for (index, (at, _, over)) in marks.iter().copied().enumerate() {
        let is_over = index % 2 == 0;
        let colour = shot.color(top(at, if is_over { over } else { -over }));
        let is_blue = colour.z > 0.6 && colour.x < 0.4;
        assert_eq!(is_blue, is_over, "the cube at {at:?}: {colour}");
    }
}

#[test]
fn req_rnd_161_the_ground_is_lit_and_shadowed_as_a_surface_of_its_colour() {
    let folder = ground(level).write("level");
    let eye = Vec3::new(20.0, 9.0, 60.0);
    let target = Vec3::new(25.0, 5.0, 64.0);
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    let cube = |scene: &mut TestScene| {
        let grey = matte(0.5, 0.5, 0.5);
        scene.cube(Vec3::new(25.0, 5.75, 64.0), Vec3::splat(1.5), grey);
    };
    let mut on_terrain = scene(eye, target, &folder);
    cube(&mut on_terrain);
    // The same picture with a plane at the height of the ground, of its colour.
    let mut on_plane = scene(eye, target, "no-such-folder");
    let grey = matte(GREY_LINEAR, GREY_LINEAR, GREY_LINEAR);
    let plane = on_plane.doc.spawn_plane().position(64.0, 5.0, 64.0);
    plane.scale(128.0, 1.0, 128.0).material(grey).build();
    cube(&mut on_plane);
    let terrain = require_gpu!(on_terrain.shoot("terrain_lit", &config, 3));
    let plane = require_gpu!(on_plane.shoot("terrain_lit_plane", &config, 3));
    let difference = terrain.difference(&plane);
    assert!(
        difference < 0.004,
        "the two pictures differ by {difference}"
    );
    // The cube throws its shadow on the ground.
    let lit = luma(terrain.color(Vec3::new(22.0, 5.0, 66.0)));
    let shadowed = luma(terrain.color(Vec3::new(23.9, 5.0, 63.4)));
    assert!(shadowed < lit * 0.7, "lit {lit}, in the shadow {shadowed}");
}

#[test]
fn req_rnd_161_the_ground_throws_its_shadow_on_itself() {
    let folder = ground(ridge).write("ridge");
    let eye = Vec3::new(28.0, 16.0, 52.0);
    let mut scene = TestScene::new(eye, Vec3::new(31.0, 5.0, 64.0));
    let terrain = Terrain::new(&folder);
    scene
        .doc
        .spawn("Ground")
        .component("Terrain", &terrain)
        .build();
    // A sun 19 degrees over the horizon, from behind the ridge.
    let to = Vec3::new(-1.0, -0.35, 0.0).normalize();
    let sun = DirectionalLight::new(to, Vec3::ONE).with_intensity(2.0);
    scene.sun(sun.with_shadows(true));
    let mut with_shadows = RenderConfig::default();
    cast_shadows(&mut with_shadows);
    let behind = Vec3::new(33.0, 5.0, 64.0);
    let open = Vec3::new(22.0, 5.0, 64.0);
    let shot = require_gpu!(scene.shoot("terrain_shadow", &with_shadows, 3));
    let (dark, lit) = (luma(shot.color(behind)), luma(shot.color(open)));
    assert!(
        dark < lit * 0.8,
        "behind the ridge {dark}, in the open {lit}"
    );
    // Without shadows the two places have the same light.
    let shot = require_gpu!(scene.shoot("terrain_no_shadow", &RenderConfig::default(), 3));
    let (same, lit) = (luma(shot.color(behind)), luma(shot.color(open)));
    assert!(
        (same - lit).abs() < lit * 0.1,
        "behind the ridge {same}, in the open {lit}"
    );
}

#[test]
fn req_rnd_161_far_ground_hides_what_is_behind_it_from_a_low_eye_only() {
    let folder = ground(ridge).write("ridge-far");
    let mark = Vec3::new(46.0, 6.0, 64.0);
    let sees = |name: &str, height: f32| {
        let mut scene = scene(Vec3::new(18.0, height, 64.0), mark, &folder);
        scene.cube(mark, Vec3::splat(1.0), glowing(Vec3::Z, 4.0));
        let shot = scene.shoot(name, &RenderConfig::default(), 2)?;
        let colour = shot.color(mark);
        Some(colour.z > 0.6 && colour.x < 0.4)
    };
    // The ridge of 4 m stands 22 m from the eye, between it and the cube.
    let low = require_gpu!(sees("terrain_far_low", 6.0));
    let high = require_gpu!(sees("terrain_far_high", 22.0));
    assert!(
        !low && high,
        "seen from 1 m over the ground: {low}; from 17 m: {high}"
    );
}

#[test]
fn req_rnd_161_no_ground_is_drawn_on_the_paved_part_of_a_road() {
    // A road of 6 m along z with its middle at x = 20 m.
    let with_road = Ground {
        road: Some((20.0, 3.0)),
        ..ground(level)
    };
    let folder = with_road.write("road");
    // From near, where the fine posts are drawn, and from high up, where wider ones are.
    for (name, height) in [("near", 13.0), ("high", 45.0)] {
        let eye = Vec3::new(20.0, height, 58.0);
        let scene = scene(eye, Vec3::new(20.5, 5.0, 64.0), &folder);
        let name = format!("terrain_road_{name}");
        let shot = require_gpu!(scene.shoot(&name, &RenderConfig::default(), 2));
        let is_red = |x: f32| {
            let colour = shot.color(Vec3::new(x, 5.0, 64.0));
            colour.x > 0.6 && colour.y < 0.35
        };
        // The ground ends 100 mm inside the paved part: 2.9 m from the middle.
        let wide = if height > 20.0 { 0.5 } else { 0.2 };
        for side in [-1.0, 1.0] {
            assert!(
                is_red(20.0 + side * (2.9 - wide)),
                "{name}: no ground on the road"
            );
            assert!(
                !is_red(20.0 + side * (2.9 + wide)),
                "{name}: ground beside the road"
            );
        }
        assert!(is_red(20.0), "{name}: no ground in the middle of the road");
    }
}
