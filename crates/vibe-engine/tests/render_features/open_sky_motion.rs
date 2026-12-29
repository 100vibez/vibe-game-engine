//! REQ-RND-156, criterion 9: with the openness of the sky, a picture in motion has no step.
//!
//! The scenes, the movements, the measure and the limit are those of REQ-RND-110, criterion 3. A
//! walk does not keep the limit yet and is not tested here (#1698).

use std::time::{Duration, Instant};

use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::{HeadlessRenderer, TextureSettings};
use vibe_engine::renderer::{AmbientLight, QualityTier, RenderConfig, SkyOpenness, SunShadows};

use crate::common::*;
use crate::far_rooms::{change_beyond_a_step, high_hall, jump, land, turn_and_tilt, SIZE, SKY};
use crate::open_sky::wait_for_cells;

/// The time of a frame. The threads that make the cells get no more than in a game.
const FRAME: Duration = Duration::from_micros(16_667);

/// A scene under the even sky, once all its cells are there.
fn at_rest(scene: TestScene, openness: SkyOpenness) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        sky_openness: openness,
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
    wait_for_cells(&mut renderer);
    renderer.set_frame_seconds(FRAME.as_secs_f32());
    Some(renderer)
}

/// The brightness of each pixel of the finished picture in each frame. The pictures are compared
/// afterwards, so that the comparison gives the threads no time.
fn film(
    renderer: &mut HeadlessRenderer,
    views: impl Iterator<Item = (Vec3, Quat)>,
) -> Vec<Vec<u8>> {
    let mut picture = |(eye, turn)| {
        let start = Instant::now();
        renderer.move_camera(eye, turn);
        let picture = renderer.render(1).expect("a frame should render");
        let green = picture.pixels().map(|pixel| pixel.0[1]).collect();
        std::thread::sleep(FRAME.saturating_sub(start.elapsed()));
        green
    };
    views.map(&mut picture).collect()
}

/// The largest change of a part of the picture in each frame beyond the movement.
fn changes(film: &[Vec<u8>]) -> Vec<f32> {
    let numbers = |picture: &[u8]| picture.iter().map(|p| f32::from(*p)).collect::<Vec<_>>();
    let change = |pair: &[Vec<u8>]| change_beyond_a_step(&numbers(&pair[0]), &numbers(&pair[1]));
    let pairs: Vec<_> = film.windows(2).collect();
    std::thread::scope(|scope| {
        let parts = pairs.chunks(pairs.len().div_ceil(6));
        let one =
            |part| scope.spawn(move || Vec::from_iter(<[_]>::iter(part).copied().map(change)));
        let parts: Vec<_> = parts.map(one).collect();
        let done = parts.into_iter().map(|part| part.join());
        done.flat_map(|part| part.expect("a comparison")).collect()
    })
}

/// The largest number, and the frame that it belongs to.
fn largest(changes: impl Iterator<Item = f32>) -> (f32, usize) {
    let frames = changes.zip(1..);
    frames.fold(
        (0.0, 0),
        |most, now| if now.0 > most.0 { now } else { most },
    )
}

/// Films a movement at every level, and without the openness to compare with.
fn has_no_step<V: Iterator<Item = (Vec3, Quat)>>(
    name: &str,
    scene: impl Fn() -> TestScene,
    views: impl Fn() -> V,
) {
    let filmed = |openness| {
        let mut renderer = at_rest(scene(), openness)?;
        let film = film(&mut renderer, views());
        // Black pictures have no step either.
        let brightest = film.iter().map(|picture| picture.iter().copied().max());
        assert!(
            brightest.min().flatten() > Some(50),
            "{name}: a dark picture"
        );
        Some(changes(&film))
    };
    let Some(off) = filmed(SkyOpenness::None) else {
        return;
    };
    println!("{name}, off: {:.3?} of 255", largest(off.into_iter()));
    let mut wrong = Vec::new();
    for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
        let changes = filmed(SkyOpenness::Cells(tier)).expect("a GPU");
        let step = largest(changes.into_iter());
        let line = format!("{name}, {tier:?}: {step:.3?} of 255");
        println!("{line}");
        if step.0 >= 0.5 {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-RND-156, criterion 9
#[test]
fn req_rnd_156_a_jump_in_a_high_hall_has_no_step() {
    has_no_step("a jump", high_hall, jump);
}

// REQ-RND-156, criterion 9
#[test]
fn req_rnd_156_a_turn_above_a_land_has_no_step() {
    has_no_step("a turn", land, turn_and_tilt);
}
