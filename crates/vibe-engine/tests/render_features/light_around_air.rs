//! The light around the air of a scene with probes (REQ-RND-109, ADR-0190).
//!
//! The fog is so thick that hardly anything is seen through it, so the picture before tone
//! mapping is the light of the air. An even sky has a brightness of 1.

use crate::common::*;
use crate::gpu_driver;
use crate::indirect_light::room;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::{HeadlessRenderer, TextureSettings};
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{
    AmbientLight, IndirectLight, LitAir, PointLight, RenderConfig, SceneBouncedLight, Sprite,
    SunShadows,
};

/// More frames than the probes of these scenes need to rest.
const AT_MOST: u32 = 2400;
/// The size of the pictures that nobody looks at.
const UNSEEN: (u32, u32) = (160, 90);
/// Fog that hides what is 10 m away but for a part in 150.
const THICK: f32 = 0.5;

fn haze(density: f32) -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: [1.0, 1.0, 1.0],
        density,
        height_falloff: 0.0,
        ..FogSettings::default()
    }
}

/// `scene` in fog under the even sky, with its probes at rest.
fn in_fog(scene: &TestScene, lit_air: LitAir, density: f32) -> Option<HeadlessRenderer> {
    let mut renderer = before_the_light(scene, lit_air, density)?;
    settle(&mut renderer, (WIDTH, HEIGHT));
    Some(renderer)
}

/// `scene` in fog under the even sky, before its first frame.
fn before_the_light(scene: &TestScene, lit_air: LitAir, density: f32) -> Option<HeadlessRenderer> {
    in_fog_under(Some(1.0), scene, (lit_air, density), (WIDTH, HEIGHT))
}

/// The same for a picture so many pixels wide and high, under an even sky of this brightness
/// that is not seen itself, or under the sky of the scene.
pub(crate) fn in_fog_under(
    even_sky: Option<f32>,
    scene: &TestScene,
    (lit_air, density): (LitAir, f32),
    (width, height): (u32, u32),
) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        indirect_light: IndirectLight::Probes,
        sun_shadows: SunShadows::None,
        lit_air,
        ..screen_effects(false)
    };
    config.debug.uniform_sky = even_sky;
    let (doc, textures) = (scene.doc.clone(), TextureSettings::default());
    let open = || HeadlessRenderer::with_textures(doc, config, &textures, width, height);
    let mut renderer = gpu_driver::open(open)?;
    let world = renderer.world_mut();
    world.insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    world.spawn((haze(density),));
    Some(renderer)
}

/// Renders frames until the probes rest, and leaves pictures of `size`.
///
/// Nobody looks at these frames. So the probes measure up to 12 times in each, as before a game shows
/// a scene (REQ-RND-105), and the pictures are small. The probes measure the same at any size.
pub(crate) fn settle(renderer: &mut HeadlessRenderer, size: (u32, u32)) {
    renderer.resize(UNSEEN.0, UNSEEN.1);
    let world = renderer.world_mut();
    let light = world.get_resource::<SceneBouncedLight>().copied();
    let light = light.unwrap_or_default();
    world.insert_resource(SceneBouncedLight {
        rounds_before_picture: u32::MAX,
        ..light
    });
    renderer.measure_light().expect("the light is measured");
    renderer.world_mut().insert_resource(light);
    // Probes that came last may still measure.
    renderer.run(2).expect("frames should render");
    let mut frames = 2;
    while renderer.probes_rest() == Some(false) {
        assert!(frames < AT_MOST, "the probes do not rest");
        renderer.run(4).expect("frames should render");
        frames += 4;
    }
    renderer.resize(size.0, size.1);
}

/// The light in the rows of the picture at a height from 0, the top, to 1.
fn rows(renderer: &mut HeadlessRenderer, height: f32) -> Vec<f32> {
    let light = renderer.render_hdr(1).expect("a frame should render");
    let y = ((HEIGHT - 1) as f32 * height) as u32;
    (0..WIDTH).map(|x| light.get_pixel(x, y).0[0]).collect()
}

fn mean(light: &[f32]) -> f32 {
    light.iter().sum::<f32>() / light.len() as f32
}

/// The mean brightness of each part of the finished picture, 16 parts across and 9 up, from 0 to
/// 255. The eye finds a step in a part long before it finds one in a pixel.
fn parts(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    let picture = renderer.render(1).expect("a frame should render");
    let (wide, high) = (WIDTH / 16, HEIGHT / 9);
    let mean_of = |part: u32| {
        let (left, top) = (part % 16 * wide, part / 16 * high);
        let places = (0..wide * high).map(|i| (left + i % wide, top + i / wide));
        let sum: u32 = places
            .map(|(x, y)| {
                picture.get_pixel(x, y).0[..3]
                    .iter()
                    .map(|v| u32::from(*v))
                    .sum::<u32>()
            })
            .sum();
        sum as f32 / (3 * wide * high) as f32
    };
    (0..16 * 9).map(mean_of).collect()
}

/// The mean light of each of the same parts, before tone mapping.
fn light_of_parts(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    light_of_parts_of(renderer, WIDTH / 16)
}

/// The mean light of square parts so many pixels wide.
fn light_of_parts_of(renderer: &mut HeadlessRenderer, size: u32) -> Vec<f32> {
    let light = renderer.render_hdr(1).expect("a frame should render");
    let across = WIDTH / size;
    let mean_of = |part: u32| {
        let (left, top) = (part % across * size, part / across * size);
        let places = (0..size * size).map(|i| (left + i % size, top + i / size));
        places.map(|(x, y)| light.get_pixel(x, y).0[0]).sum::<f32>() / (size * size) as f32
    };
    (0..across * (HEIGHT / size)).map(mean_of).collect()
}

/// The same parts as a screen without a tone curve shows them, from 0 to 255, not rounded.
fn shown_parts(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    let shown = |light: f32| 255.0 * light.max(0.0).powf(1.0 / 2.2);
    light_of_parts(renderer).into_iter().map(shown).collect()
}

/// The largest difference between two lists.
fn largest(a: &[f32], b: &[f32]) -> f32 {
    let change = |(a, b): (&f32, &f32)| (a - b).abs();
    a.iter().zip(b).map(change).fold(0.0, f32::max)
}

/// A black card over the whole picture, `distance` metres before a camera at `eye` that looks
/// along -Z, so that only the air before it is seen. The probes do not know it.
fn card(renderer: &mut HeadlessRenderer, eye: Vec3, distance: f32) -> Entity {
    let black = Sprite {
        color: [0.0, 0.0, 0.0, 1.0],
        ..Default::default()
    };
    // The view is 60 degrees high and 16 to 9; a sprite has 100 units in a metre.
    let place = Transform::from_position(eye - Vec3::Z * distance)
        .with_scale(Vec3::splat(distance * 2.1 * 100.0));
    renderer.world_mut().spawn((place, black))
}

/// Criterion 1: no light of the sky is in the air of a closed room.
#[test]
fn req_rnd_109_the_air_of_a_closed_room_is_dark() {
    let mut closed = room(&matte(0.5, 0.5, 0.5), false);
    closed.exposed(0.0);
    let mut open = require_gpu!(in_fog(&closed, LitAir::None, THICK));
    let mut dark = in_fog(&closed, LitAir::Volume, THICK).expect("the same GPU");
    for height in [0.1, 0.5, 0.9] {
        let (open, dark) = (rows(&mut open, height), rows(&mut dark, height));
        println!("open {}, closed {}", mean(&open), mean(&dark));
        assert!(mean(&open) > 0.1, "the fog has light: {}", mean(&open));
        assert!(dark.iter().all(|light| light.is_finite() && *light >= 0.0));
        assert!(mean(&dark) < 0.01 * mean(&open), "{}", mean(&dark));
    }
}

/// Criterion 2: over wide ground the light from above is that of the sky, and the light from
/// below what the ground gives back of it: together half of 1 and the colour of the ground.
#[test]
fn req_rnd_109_the_air_over_the_ground_has_the_light_of_the_ground() {
    for ground in [0.0, 0.5] {
        // So low that the sky below the edge of the ground, 17 m behind the card, is a hundredth.
        let eye = Vec3::Y * 0.4;
        let mut scene = TestScene::new(eye, eye - Vec3::Z);
        scene.exposed(0.0);
        scene.sun(sun_light().with_intensity(0.0));
        let paint = matte(ground, ground, ground);
        scene.cube(Vec3::Y * -0.5, Vec3::new(50.0, 1.0, 50.0), paint.clone());
        // The grid of the probes ends above the highest thing of the scene.
        scene.cube(Vec3::new(24.0, 3.0, 24.0), Vec3::new(0.5, 6.0, 0.5), paint);
        // The card hides all that has the light of probes, so these need not rest.
        let mut sky = require_gpu!(before_the_light(&scene, LitAir::None, THICK));
        let mut air = in_fog(&scene, LitAir::Volume, THICK).expect("the same GPU");
        for renderer in [&mut sky, &mut air] {
            card(renderer, eye, 8.0);
        }
        let share = mean(&rows(&mut air, 0.5)) / mean(&rows(&mut sky, 0.5));
        let right = 0.5 + 0.5 * ground;
        println!("over ground of {ground}: {share}, not {right}");
        assert!((share / right - 1.0).abs() < 0.05, "{share}, not {right}");
    }
}

/// A room of 8 x 4 x 30 m without a window, with walls of 0.2 m, seen along its length.
fn long_room() -> TestScene {
    let eye = Vec3::new(1.5, 1.6, 5.0);
    let mut scene = TestScene::new(eye, eye - Vec3::Z);
    scene.exposed(0.0);
    scene.sun(sun_light().with_intensity(0.0));
    let paint = || matte(0.5, 0.5, 0.5);
    // Not so wide that the probes need a grid that follows the camera.
    scene.cube(Vec3::Y * -0.9, Vec3::new(40.0, 1.0, 40.0), paint());
    for side in [-1.0, 1.0] {
        for (outward, size) in [
            (Vec3::X * 4.1, Vec3::new(0.2, 4.4, 30.4)),
            (Vec3::Y * 2.1, Vec3::new(8.4, 0.2, 30.4)),
            (Vec3::Z * 15.1, Vec3::new(8.4, 4.4, 0.2)),
        ] {
            scene.cube(Vec3::Y * 2.0 + outward * side, size, paint());
        }
    }
    scene
}

/// Criterion 8: the daylight outside does not come into the air before the walls of a dark room,
/// as bands that crawl when the camera walks.
#[test]
fn req_rnd_109_the_walls_of_a_dark_room_have_no_bands() {
    let mut lit = require_gpu!(in_fog(&long_room(), LitAir::Volume, 0.04));
    // Fog that takes light and gives none: what is left is the light of the walls themselves.
    let mut black = before_the_light(&long_room(), LitAir::Volume, 0.0).expect("the same GPU");
    let color = [0.0; 3];
    black.world_mut().spawn((FogSettings {
        color,
        ..haze(0.04)
    },));
    settle(&mut black, (WIDTH, HEIGHT));
    let mut light = |step: u32| {
        let eye = Vec3::new(1.5, 1.6, 5.0 - 0.05 * step as f32);
        let [lit, black] = [&mut lit, &mut black].map(|renderer| {
            renderer.move_camera(eye, Quat::IDENTITY);
            light_of_parts_of(renderer, WIDTH / 80)
        });
        // Where the walls themselves leak, at their seams, they are far brighter than elsewhere.
        let mut sorted = black.clone();
        sorted.sort_by(f32::total_cmp);
        let leaks = 4.0 * sorted[sorted.len() / 2];
        let air = |(lit, black): (&f32, &f32)| (*black < leaks).then_some(lit - black);
        lit.iter().zip(&black).map(air).collect::<Vec<_>>()
    };
    let (mut outline, mut change) = (0.0_f32, 0.0_f32);
    let mut before: Option<Vec<Option<f32>>> = None;
    let apart = |a: Option<f32>, b: Option<f32>| a.zip(b).map_or(0.0, |(a, b)| (a - b).abs());
    for step in 0..12 {
        let now = light(step);
        for row in now.chunks(80) {
            outline = row
                .windows(2)
                .fold(outline, |most, two| most.max(apart(two[0], two[1])));
        }
        if let Some(before) = &before {
            let pairs = now.iter().zip(before);
            change = pairs.fold(change, |most, (a, b)| most.max(apart(*a, *b)));
        }
        before = Some(now);
    }
    // Two steps of 255 at middle grey are 3.8 % of a light.
    let [outline, change] = [outline, change].map(|light| light / 0.038);
    println!("2 of 255 on a wall as bright as {outline} of the sky, in a frame {change}");
    assert!(outline < 0.02 && change < 0.02, "{outline}, {change}");
}

/// The eye of the walk, in the middle of a dark hall 60 m wide, 30 m high and 240 m long.
const IN_HALL: Vec3 = Vec3::new(0.0, 15.0, 0.0);

/// The hall. It is the same everywhere along its length, and too large for one grid.
fn hall() -> TestScene {
    let mut scene = TestScene::new(IN_HALL, IN_HALL - Vec3::Z);
    scene.exposed(0.0);
    scene.sun(sun_light().with_intensity(0.0));
    let paint = || matte(0.2, 0.2, 0.2);
    for side in [-1.0, 1.0] {
        for (outward, size) in [
            (Vec3::X * 30.5, Vec3::new(1.0, 32.0, 242.0)),
            (Vec3::Y * 15.5, Vec3::new(62.0, 1.0, 242.0)),
            (Vec3::Z * 120.5, Vec3::new(62.0, 32.0, 1.0)),
        ] {
            scene.cube(IN_HALL + outward * side, size, paint());
        }
    }
    scene
}

/// Criterion 3: a walk through a hall that is the same everywhere changes nothing in its air,
/// though the grid of the probes goes along by whole cells, and the air beyond its reach is lit
/// by the sky.
#[test]
fn req_rnd_109_a_walk_past_the_reach_of_the_probes_has_no_step() {
    let mut renderer = require_gpu!(in_fog(&hall(), LitAir::Volume, 0.03));
    let before_eye = card(&mut renderer, IN_HALL, 24.0);
    // The card hides all that has the light of probes, so these need not rest.
    let mut sky = before_the_light(&hall(), LitAir::None, 0.03).expect("the same GPU");
    card(&mut sky, IN_HALL, 24.0);
    let full = mean(&rows(&mut sky, 0.5));
    let mut before: Option<[Vec<f32>; 2]> = None;
    let (mut light, mut part) = (0.0_f32, 0.0_f32);
    // 6 m in steps of 5 cm: 3 m/s at 60 frames in a second, over more than two cells.
    for step in 0..120 {
        let place = IN_HALL - Vec3::Z * 0.05 * step as f32;
        renderer.move_camera(place, Quat::IDENTITY);
        let world = renderer.world_mut();
        let mut card = world.get_mut::<Transform>(before_eye).expect("the card");
        card.position = place - Vec3::Z * 24.0;
        let now = [rows(&mut renderer, 0.5), parts(&mut renderer)];
        if let Some([row, picture]) = &before {
            light = light.max(largest(&now[0], row) / full);
            part = part.max(largest(&now[1], picture));
        }
        before = Some(now);
    }
    println!("in a frame: {light} of the light of the open fog, {part} of 255 in a part");
    assert!(light < 1.0 / 255.0, "{light}");
    assert!(part < 0.5, "{part}");
}

/// The brightness of each pixel of the finished picture, from 0 to 255.
fn brightness(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    let picture = renderer.render(1).expect("a frame should render");
    picture
        .pixels()
        .map(|pixel| f32::from(pixel.0[0]))
        .collect()
}

/// The largest change of a part of the picture that a turn up or down by less than a pixel does
/// not explain. The turn brings an edge to the next row, so a pixel counts only as far as it
/// leaves the range of itself and the pixels above and below it in the frame before.
fn change_beyond_a_turn(before: &[f32], now: &[f32]) -> f32 {
    let (wide, high) = (WIDTH as usize, HEIGHT as usize);
    let mut parts = [0.0_f32; 16 * 9];
    for (i, light) in now.iter().enumerate() {
        let (x, y) = (i % wide, i / wide);
        let near = [y.saturating_sub(1), y, (y + 1).min(high - 1)].map(|y| before[y * wide + x]);
        let low = near.into_iter().fold(f32::MAX, f32::min);
        let bright = near.into_iter().fold(f32::MIN, f32::max);
        parts[y * 9 / high * 16 + x * 16 / wide] += light - light.clamp(low, bright);
    }
    let pixels = (wide * high / parts.len()) as f32;
    parts
        .iter()
        .fold(0.0, |most, part| most.max(part.abs() / pixels))
}

/// Criterion 3, and REQ-RND-066, criterion 6: near the floor of a hall that is higher than the
/// grid of the probes, a turn past the horizon leaves the grid where it is, and with it the
/// light of the air and of the walls.
///
/// The grid once followed the view line, which comes to the height of the middle of the grid
/// inside this hall from 0.8 degrees up on, more than 100 m ahead.
#[test]
fn req_rnd_109_a_turn_past_the_horizon_has_no_step() {
    let air = require_gpu!(step_of_a_turn(LitAir::Volume, 0.03, Some(17.0)));
    println!("in a frame of the turn: the air {air} of 255");
    assert!(air < 0.5, "{air}");
}

/// The same for the light of the walls, without fog.
#[test]
fn req_rnd_066_a_turn_past_the_horizon_leaves_the_light_of_the_walls() {
    let walls = require_gpu!(step_of_a_turn(LitAir::None, 0.0, None));
    println!("in a frame of the turn: the walls {walls} of 255");
    assert!(walls < 0.5, "{walls}");
}

/// The largest change of a part of the picture in a frame of a turn from 1 degree below the horizon
/// to 1.5 above it, with a card so many metres before the camera.
fn step_of_a_turn(lit_air: LitAir, density: f32, distance: Option<f32>) -> Option<f32> {
    let eye = Vec3::new(0.0, 1.7, 60.0);
    let mut renderer = before_the_light(&hall(), lit_air, density)?;
    let hides = distance.map(|distance| card(&mut renderer, eye, distance));
    let mut before: Option<Vec<f32>> = None;
    let mut step = 0.0_f32;
    for frame in 0..=250 {
        let up = Quat::from_rotation_x((-1.0 + 0.01 * frame as f32).to_radians());
        renderer.move_camera(eye, up);
        if let Some((card, distance)) = hides.zip(distance) {
            let world = renderer.world_mut();
            let mut card = world.get_mut::<Transform>(card).expect("the card");
            card.position = eye + up * Vec3::NEG_Z * distance;
            card.rotation = up;
        }
        if frame == 0 {
            settle(&mut renderer, (WIDTH, HEIGHT));
        }
        let now = brightness(&mut renderer);
        step = before.map_or(step, |old| step.max(change_beyond_a_turn(&old, &now)));
        before = Some(now);
    }
    Some(step)
}

/// Criterion 4: the bounced light of a lamp comes into the air of a closed room and leaves it
/// as evenly as it does on the walls, and no more of it stays.
#[test]
fn req_rnd_109_the_light_of_a_lamp_comes_and_goes_as_on_the_walls() {
    let mut closed = room(&matte(0.7, 0.7, 0.7), false);
    closed.exposed(0.0);
    let follow = |lit_air: LitAir, density: f32| {
        let mut renderer = in_fog(&closed, lit_air, density)?;
        let before = light_of_parts(&mut renderer);
        let lamp = PointLight::new(Vec3::ONE, 20.0)
            .with_intensity(4.0)
            .with_shadows(false);
        let place = Transform::from_position(Vec3::new(2.0, 2.5, 1.0));
        let lamp = renderer.world_mut().spawn((place, lamp));
        let mut frames = || (0..180).map(|_| light_of_parts(&mut renderer)).collect();
        let on: Vec<Vec<f32>> = frames();
        settle(&mut renderer, (WIDTH, HEIGHT));
        let full = light_of_parts(&mut renderer);
        renderer.world_mut().despawn(lamp);
        let mut frames = || (0..180).map(|_| light_of_parts(&mut renderer)).collect();
        let off: Vec<Vec<f32>> = frames();
        settle(&mut renderer, (WIDTH, HEIGHT));
        let after = light_of_parts(&mut renderer);
        let left: Vec<f32> = after.iter().zip(&before).map(|(a, b)| a - b).collect();
        Some((on, off, full, left))
    };
    let walls = require_gpu!(follow(LitAir::None, 0.0));
    let air = follow(LitAir::Volume, THICK).expect("the same GPU");
    // Of all parts of the picture, the largest change in a frame after the first, which has the
    // light that comes straight from the lamp, and what stays: as shares of the bounced light.
    let [walls, air] = [walls, air].map(|(on, off, full, left)| {
        let bounced: Vec<f32> = full.iter().zip(&on[0]).map(|(f, o)| f - o).collect();
        let worst = |of: &dyn Fn(usize) -> f32| {
            let shares = (0..bounced.len()).map(|part| of(part) / bounced[part]);
            shares.fold(0.0, f32::max)
        };
        assert!(bounced.iter().all(|light| *light > 0.0), "{bounced:?}");
        let step = |frames: &[Vec<f32>]| {
            let change = |two: &[Vec<f32>], part: usize| (two[1][part] - two[0][part]).abs();
            let pairs = || frames.windows(2);
            worst(&|part| pairs().map(|two| change(two, part)).fold(0.0, f32::max))
        };
        [step(&on), step(&off), worst(&|part| left[part])]
    });
    println!("steps on and off, and what stays: walls {walls:?}, air {air:?}");
    for (air, wall) in air.into_iter().zip(walls) {
        assert!(air < 1.2 * wall + 0.01, "{air} against {wall}");
    }
}

/// Criterion 5: while the probes gather, the air changes as evenly as the scene asks for.
///
/// Air is so even that a whole part of the picture goes to the next of its 255 steps in the same
/// frame. So the light is taken before it is rounded, and multiplied by what the tone curve makes
/// of its whole change.
#[test]
fn req_rnd_109_the_air_follows_the_probes_as_evenly_as_the_scene_asks() {
    let mut open = room(&matte(0.7, 0.7, 0.7), true);
    open.exposed(0.0);
    let change = |largest_step: f32| {
        let mut renderer = before_the_light(&open, LitAir::Volume, THICK)?;
        renderer.world_mut().insert_resource(SceneBouncedLight {
            largest_step,
            // Few, so that most of the light arrives while the picture is seen.
            rounds_before_picture: 2,
        });
        card(&mut renderer, Vec3::new(0.0, 1.5, 2.5), 2.4);
        renderer.measure_light().expect("the light is measured");
        let first = parts(&mut renderer);
        let frames: Vec<Vec<f32>> = (0..150).map(|_| shown_parts(&mut renderer)).collect();
        let last = parts(&mut renderer);
        let curve = (0..first.len())
            .filter(|&part| (last[part] - first[part]).abs() > 4.0)
            .map(|part| (last[part] - first[part]) / (frames[149][part] - frames[0][part]))
            .fold(1.0, f32::max);
        let steps = frames.windows(2).map(|two| largest(&two[1], &two[0]));
        Some((steps.fold(0.0, f32::max) * curve, largest(&last, &first)))
    };
    let (usual, whole) = require_gpu!(change(2.0));
    let (smaller, _) = change(0.5).expect("the same GPU");
    println!("in a frame: {usual} of 255 with a step of 2, {smaller} with 0.5; in all {whole}");
    assert!(whole > 4.0, "the light arrives in the picture: {whole}");
    assert!(usual <= 2.0, "{usual}");
    assert!(smaller <= 0.5, "{smaller}");
    assert!(smaller < 0.7 * usual, "{smaller} against {usual}");
}
