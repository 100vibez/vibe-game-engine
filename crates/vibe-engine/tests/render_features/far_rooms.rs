//! Rooms far from the camera in a large scene have the light of their place (REQ-RND-110).
//!
//! The hall is that of issue #1462: 6 × 4 × 108 m inside, with walls of 0.4 m, on a plain of
//! 200 × 200 m under an even sky, with or without windows of 2 × 1.5 m every 12 m on its left side.

use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::{HeadlessRenderer, TextureSettings};
use vibe_engine::renderer::{
    AmbientLight, CameraExposure, IndirectLight, Material, RenderConfig, SunShadows,
};

use crate::common::*;
use crate::rest::settle;

/// Pixels of the picture: a board 84 m away is 6 of them wide.
pub(crate) const SIZE: (u32, u32) = (1280, 720);
/// The brightness of the sky, in cd/m².
pub(crate) const SKY: f32 = 5000.0;
/// The exposure of the pictures.
const EV100: f32 = 9.0;
pub(crate) const EYE: Vec3 = Vec3::new(0.0, 2.0, 12.0);
/// The ends of the hall inside.
const NEAR_END: f32 = 14.0;
const FAR_END: f32 = -94.0;
const WALL: f32 = 0.4;

/// Grey boards that face the camera, and the far end: where their middle is, and their light in
/// cd/m² in the hall with windows, path traced in Blender (Cycles) with 1,024 samples and 32
/// bounces, nothing clamped or denoised (ADR-0191).
const BOARDS: [(Vec3, f32); 8] = [
    (Vec3::new(2.6, 2.0, 0.0), 26.2),
    (Vec3::new(2.6, 2.0, -12.0), 27.4),
    (Vec3::new(2.6, 2.0, -24.0), 27.6),
    (Vec3::new(2.4, 2.0, -36.0), 27.9),
    (Vec3::new(2.0, 2.0, -48.0), 29.6),
    (Vec3::new(1.4, 2.0, -60.0), 31.0),
    (Vec3::new(0.5, 2.0, -72.0), 29.5),
    (Vec3::new(-1.5, 2.0, FAR_END), 35.8),
];
/// The light of a grey board in the open under this sky.
const IN_THE_OPEN: f32 = 2538.0;

/// A box between two corners.
fn block(scene: &mut TestScene, low: [f32; 3], high: [f32; 3]) {
    let (low, high) = (Vec3::from(low), Vec3::from(high));
    let grey = Material {
        roughness: 1.0,
        ..matte(0.5, 0.5, 0.5)
    };
    scene.cube((low + high) / 2.0, high - low, grey);
}

pub(crate) fn hall(windows: bool) -> TestScene {
    let mut scene = TestScene::new(EYE, EYE - Vec3::Z);
    scene.exposed(EV100);
    let scene_of = &mut scene;
    let (first, last) = (FAR_END - WALL, NEAR_END + WALL);
    block(scene_of, [-100.0, -1.4, -140.0], [100.0, -0.4, 60.0]);
    let side = 3.0 + WALL;
    block(scene_of, [-side, -WALL, first], [side, 0.0, last]);
    block(scene_of, [-side, 4.0, first], [side, 4.0 + WALL, last]);
    block(scene_of, [3.0, 0.0, first], [side, 4.0, last]);
    block(scene_of, [-3.0, 0.0, NEAR_END], [3.0, 4.0, last]);
    block(scene_of, [-3.0, 0.0, first], [3.0, 4.0, FAR_END]);
    if windows {
        block(scene_of, [-side, 0.0, first], [-3.0, 1.2, last]);
        block(scene_of, [-side, 2.7, first], [-3.0, 4.0, last]);
        let mut from = last;
        for window in 0..9 {
            let to = 7.0 - 12.0 * window as f32;
            block(scene_of, [-side, 1.2, to], [-3.0, 2.7, from]);
            from = to - 2.0;
        }
        block(scene_of, [-side, 1.2, first], [-3.0, 2.7, from]);
    } else {
        block(scene_of, [-side, 0.0, first], [-3.0, 4.0, last]);
    }
    for (board, _) in &BOARDS[..7] {
        let (x, z) = (board.x, board.z);
        block(scene_of, [x - 0.4, 1.0, z - 0.05], [x + 0.4, 3.0, z]);
    }
    scene
}

/// The hall with the light of its probes, once they are at rest.
fn lit(windows: bool) -> Option<HeadlessRenderer> {
    at_rest(hall(windows))
}

/// A scene under the even sky with the light of its probes, once they are at rest.
fn at_rest(scene: TestScene) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        indirect_light: IndirectLight::Probes,
        sun_shadows: SunShadows::None,
        ..screen_effects(false)
    };
    config.debug.uniform_sky = Some(SKY);
    let (doc, textures) = (scene.doc, TextureSettings::default());
    let open = || HeadlessRenderer::with_textures(doc, config, &textures, SIZE.0, SIZE.1);
    let mut renderer = crate::gpu_driver::open(open)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    settle(&mut renderer, SIZE);
    Some(renderer)
}

/// The light of the boards and the far end, in cd/m²: the mean over the part of each for which the
/// path tracer has it, 0.4 × 1 m of a board and 1.2 × 1.5 m of the far end.
fn boards(renderer: &mut HeadlessRenderer) -> [f32; 8] {
    let light = renderer.render_hdr(1).expect("a frame should render");
    let pixels_at_one = SIZE.1 as f32 / 2.0 / 30.0_f32.to_radians().tan();
    let exposure = CameraExposure::new(EV100).exposure();
    BOARDS.map(|(board, _)| {
        let part = if board.z == FAR_END {
            (1.2, 1.5)
        } else {
            (0.4, 1.0)
        };
        let scale = pixels_at_one / (EYE.z - board.z);
        let x = SIZE.0 as f32 / 2.0 + (board.x - EYE.x) * scale;
        let y = SIZE.1 as f32 / 2.0 - (board.y - EYE.y) * scale;
        let pixels = |middle: f32, wide: f32| {
            let half = (wide * scale / 2.0).max(1.0);
            (middle - half).round() as u32..(middle + half).round() as u32
        };
        let (across, down) = (pixels(x, part.0), pixels(y, part.1));
        let count = across.len() * down.len();
        let all = down.flat_map(|y| across.clone().map(move |x| (x, y)));
        let sum: f32 = all.map(|(x, y)| light.get_pixel(x, y).0[1]).sum();
        sum / count as f32 / exposure
    })
}

/// Criterion 1: a closed hall is dark at every distance.
#[test]
fn req_rnd_110_a_closed_hall_is_dark_at_every_distance() {
    let mut renderer = require_gpu!(lit(false));
    let light = boards(&mut renderer);
    println!("the closed hall: {light:.2?} cd/m²");
    assert!(light.iter().all(|light| *light < 0.01 * IN_THE_OPEN));
}

/// Criterion 2: with windows, the light of each board is near the path traced one.
#[test]
fn req_rnd_110_the_light_of_a_far_room_is_that_of_the_path_tracer() {
    let mut renderer = require_gpu!(lit(true));
    let light = boards(&mut renderer);
    let parts: Vec<_> = light.iter().zip(BOARDS).map(|(l, (_, t))| l / t).collect();
    println!("the hall with windows: {light:.1?} cd/m², {parts:.2?} of the path traced light");
    assert!(
        parts.iter().all(|part| (part - 1.0).abs() < 0.25),
        "{parts:?}"
    );
}

/// The brightness of each pixel of the finished picture, from 0 to 255.
fn brightness(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    let picture = renderer.render(1).expect("a frame should render");
    let of_pixel = |pixel: &image::Rgba<u8>| f32::from(pixel.0[1]);
    picture.pixels().map(of_pixel).collect()
}

/// The least and the most of each pixel and those up to `reach` before and after it, `step` apart.
fn spread((low, high): (&[f32], &[f32]), step: usize, line: usize, reach: usize) -> [Vec<f32>; 2] {
    let around = |i: usize| {
        let at = i / step % line;
        let first = i - at.min(reach) * step;
        let last = i + (line - 1 - at).min(reach) * step;
        (first..=last).step_by(step)
    };
    let all = 0..low.len();
    let least = |i| around(i).map(|k| low[k]).fold(f32::MAX, f32::min);
    let most = |i| around(i).map(|k| high[k]).fold(f32::MIN, f32::max);
    [all.clone().map(least).collect(), all.map(most).collect()]
}

/// The largest change of a part of the picture (16 × 9 parts) that a shift by up to 12 pixels does
/// not explain.
pub(crate) fn change_beyond_a_step(before: &[f32], now: &[f32]) -> f32 {
    let (wide, high) = (SIZE.0 as usize, SIZE.1 as usize);
    let rows = spread((before, before), 1, wide, 12);
    let [low, most] = spread((&rows[0], &rows[1]), wide, high, 12);
    let mut parts = [0.0_f32; 16 * 9];
    for (i, light) in now.iter().enumerate() {
        let (x, y) = (i % wide, i / wide);
        parts[y * 9 / high * 16 + x * 16 / wide] += light - light.clamp(low[i], most[i]);
    }
    let pixels = (wide * high / parts.len()) as f32;
    parts
        .iter()
        .fold(0.0_f32, |most, part| most.max(part.abs()))
        / pixels
}

/// The largest change of a part of the picture in a frame while the camera goes through `views`.
fn largest_change(
    renderer: &mut HeadlessRenderer,
    views: impl Iterator<Item = (Vec3, Quat)>,
) -> f32 {
    let mut before = brightness(renderer);
    let mut most = 0.0_f32;
    for (eye, turn) in views {
        renderer.move_camera(eye, turn);
        let now = brightness(renderer);
        most = most.max(change_beyond_a_step(&before, &now));
        before = now;
    }
    println!("in a frame: {most} of 255 beyond the movement");
    most
}

/// Criterion 3: on a walk through the hall with windows, no part of the picture changes at once.
#[test]
fn req_rnd_110_a_walk_through_a_hall_has_no_step() {
    let mut renderer = require_gpu!(lit(true));
    // 4 m in steps of 5 cm.
    let walk = (1..=80).map(|step| (EYE - Vec3::Z * 0.05 * step as f32, Quat::IDENTITY));
    assert!(largest_change(&mut renderer, walk) < 0.5);
}

/// Criterion 3: nor during a jump of 1.2 m in a closed hall of 60 × 30 × 240 m, where the far floor
/// is read in other cells from higher up.
#[test]
fn req_rnd_110_a_jump_in_a_high_hall_has_no_step() {
    let mut renderer = require_gpu!(at_rest(high_hall()));
    assert!(largest_change(&mut renderer, jump()) < 0.5);
}

/// The eye in the high hall before the jump.
const STANDING: Vec3 = Vec3::new(0.0, 1.7, 0.0);

pub(crate) fn high_hall() -> TestScene {
    let eye = STANDING;
    let mut scene = TestScene::new(eye, eye - Vec3::Z);
    scene.exposed(EV100);
    block(&mut scene, [-31.0, -1.0, -121.0], [31.0, 0.0, 121.0]);
    block(&mut scene, [-31.0, 30.0, -121.0], [31.0, 31.0, 121.0]);
    for side in [-31.0, 30.0] {
        block(&mut scene, [side, 0.0, -121.0], [side + 1.0, 30.0, 121.0]);
    }
    for end in [-121.0, 120.0] {
        block(&mut scene, [-30.0, 0.0, end], [30.0, 30.0, end + 1.0]);
    }
    scene
}

/// A jump of 1.2 m.
pub(crate) fn jump() -> impl Iterator<Item = (Vec3, Quat)> {
    (0..=60).map(|frame| {
        let part = frame as f32 / 60.0;
        (
            STANDING + Vec3::Y * 4.8 * part * (1.0 - part),
            Quat::IDENTITY,
        )
    })
}

/// Criterion 3: nor when a camera 20 m above a land of 2,000 m with houses turns or tilts.
#[test]
fn req_rnd_110_a_turn_above_a_land_has_no_step() {
    let mut renderer = require_gpu!(at_rest(land()));
    assert!(largest_change(&mut renderer, turn_and_tilt()) < 0.5);
}

/// The eye above the land.
const ABOVE: Vec3 = Vec3::new(0.0, 20.0, 0.0);

pub(crate) fn land() -> TestScene {
    let eye = ABOVE;
    let mut scene = TestScene::new(eye, eye - Vec3::new(0.0, 3.0, 10.0));
    scene.exposed(12.0);
    block(&mut scene, [-1000.0, -1.0, -1000.0], [1000.0, 0.0, 1000.0]);
    for house in 0..400 {
        let (x, z) = ((house % 20) as f32, (house / 20) as f32);
        let (x, z) = (x * 30.0 - 290.0, z * 30.0 - 290.0);
        let height = 4.0 + (house * 7 % 5) as f32 * 2.0;
        block(&mut scene, [x, 0.0, z], [x + 10.0, height, z + 8.0]);
    }
    scene
}

/// A turn by 20 degrees, and then a tilt by as much.
pub(crate) fn turn_and_tilt() -> impl Iterator<Item = (Vec3, Quat)> {
    let turned = |yaw: f32, pitch: f32| Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
    let angle = |frame: i32| (frame as f32 * 0.25).to_radians();
    let turn = (0..80).map(move |frame| (ABOVE, turned(angle(frame), -0.29)));
    let tilt = (0..80).map(move |frame| (ABOVE, turned(angle(79), -0.29 + angle(frame))));
    turn.chain(tilt)
}
