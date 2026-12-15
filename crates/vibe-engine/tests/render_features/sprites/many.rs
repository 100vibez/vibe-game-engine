//! What many moving sprites cost: a shooter with thousands of bullets (REQ-RND-067).

use std::time::Instant;

use super::stage::*;
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{RenderConfig, Smoothing, Sprite};

/// The bytes of a sprite in the buffer.
const ROW: u64 = 72;

/// The pictures of the bullets: 8 × 8 pixels, each of its own colour.
const COLORS: [[u8; 4]; 8] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
    [255, 0, 255, 255],
    [0, 255, 255, 255],
    [255, 128, 0, 255],
    [128, 0, 255, 255],
];

fn names() -> [String; 8] {
    std::array::from_fn(|index| format!("bullet{index}.png"))
}

fn stage(smoothing: Smoothing, size: u32) -> Option<Stage> {
    let names = names();
    let files: Vec<_> = (names.iter().zip(COLORS))
        .map(|(name, color)| {
            let name: &'static str = Box::leak(name.clone().into_boxed_str());
            (name, picture(size, size, |x, y| hollow(size, x, y, color)))
        })
        .collect();
    let config = RenderConfig {
        smoothing,
        ..plain()
    };
    Stage::with(View::Flat, &files, &config)
}

/// A pixel of a bullet. One larger than 8 pixels is transparent but for a ring of 3 pixels, as
/// the outline of something round.
fn hollow(size: u32, x: u32, y: u32, color: [u8; 4]) -> [u8; 4] {
    let middle = (size as f32 - 1.0) * 0.5;
    let from_middle = (x as f32 - middle).hypot(y as f32 - middle);
    let is_ring = size <= 8 || (middle - 3.0..middle).contains(&from_middle);
    [color[0], color[1], color[2], if is_ring { 255 } else { 0 }]
}

/// The place of a bullet in a frame: they fly over the view in lines, all at Z = 0.
fn bullet(index: u32, frame: u32) -> Transform {
    let mixed = |factor: u32| (index.wrapping_mul(factor) % 1009) as f32 / 1009.0;
    let x = (mixed(37) * 480.0 + frame as f32 * (1.0 + mixed(11) * 3.0)) % 480.0 - 240.0;
    let y = mixed(101) * 270.0 - 135.0;
    at(x, y, 0.0)
}

/// The times of one case, medians in milliseconds.
#[derive(Debug, Default)]
struct Times {
    read: f64,
    prepare: f64,
    pass_cpu: f64,
    pass_gpu: f64,
    frame: f64,
}

/// Runs frames in which `moving` of the bullets move, and measures them.
fn measure(stage: &mut Stage, bullets: &[Entity], moving: usize) -> Times {
    let mut columns: [Vec<f64>; 5] = Default::default();
    for frame in 0..140u32 {
        let world = stage.renderer.world_mut();
        // Those that move are spread over all, as in the order of drawing.
        let every = bullets.len() / moving;
        for (index, entity) in (0..).zip(bullets).step_by(every) {
            *world.get_mut::<Transform>(*entity).expect("a bullet") = bullet(index, frame);
        }
        let start = Instant::now();
        stage.renderer.run(1).expect("a frame should render");
        let whole = start.elapsed().as_secs_f64() * 1000.0;
        let Some(report) = stage.renderer.frame_times().filter(|_| frame >= 40) else {
            continue;
        };
        let ms = |time: std::time::Duration| time.as_secs_f64() * 1000.0;
        let pass = report.passes.iter().find(|pass| pass.name == "sprites");
        let pass = pass.expect("the sprite pass");
        let values = [
            ms(report.steps[0].cpu),
            ms(report.steps[1].cpu),
            ms(pass.cpu),
            pass.gpu.map_or(f64::NAN, ms),
            whole,
        ];
        columns.iter_mut().zip(values).for_each(|(c, v)| c.push(v));
    }
    let [read, prepare, pass_cpu, pass_gpu, frame] = columns.map(|mut times| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    });
    Times {
        read,
        prepare,
        pass_cpu,
        pass_gpu,
        frame,
    }
}

/// The bullets of a case, `count` of them, each with one of the first `pictures` pictures in
/// turn.
fn shoot(count: u32, pictures: u32) -> Option<(Stage, Vec<Entity>)> {
    shoot_with(stage(Smoothing::None, 8)?, count, pictures)
}

fn shoot_with(mut stage: Stage, count: u32, pictures: u32) -> Option<(Stage, Vec<Entity>)> {
    let names = names();
    let bullets = (0..count).map(|index| {
        let name = &names[(index % pictures) as usize];
        let sprite = Sprite::new(name.as_str()).with_pixels_per_unit(1.0);
        stage.add(sprite, bullet(index, 0))
    });
    let bullets = bullets.collect();
    stage.renderer.run(3).expect("frames should render");
    Some((stage, bullets))
}

/// How long frames with 1,000 to 50,000 bullets take when all move, and when one in 200 moves,
/// with one picture and with eight that alternate. A measurement, not a check. Run it with
/// `cargo test --release -p vibe-engine --all-features --test render_features -- --ignored
/// --nocapture many_bullets`.
#[test]
#[ignore = "a measurement"]
fn time_of_many_bullets() {
    println!(
        "bullets | moving | pictures | draw calls | sent KB | read | prepare | pass CPU | \
         pass GPU | frame (ms)"
    );
    let cases = [
        (1_000, 1_000),
        (10_000, 10_000),
        (50_000, 50_000),
        (50_000, 250),
    ];
    for (count, moving) in cases {
        for pictures in [1, 8] {
            let (mut stage, bullets) = require_gpu!(shoot(count, pictures));
            stage.renderer.set_measuring(true);
            let times = measure(&mut stage, &bullets, moving);
            let counts = stage.renderer.frame_counts();
            let sent = counts.uploaded_bytes as f64 / 1024.0;
            println!(
                "{count} | {moving} | {pictures} | {} | {sent:.0} | {:.3} | {:.3} | {:.3} | {:.3} \
                 | {:.3}",
                counts.draw_calls,
                times.read,
                times.prepare,
                times.pass_cpu,
                times.pass_gpu,
                times.frame
            );
        }
    }
}

/// How long the pass takes on the GPU for sprites that are mostly transparent, with temporal
/// anti-aliasing: it then also draws their motion around what is seen of them (issue #898). A
/// measurement, not a check. Run it as `time_of_many_bullets` is run, with the filter
/// `hollow_bullets`.
#[test]
#[ignore = "a measurement"]
fn time_of_hollow_bullets_with_temporal_smoothing() {
    println!("bullets | size | pass GPU, none | pass GPU, temporal (ms)");
    for (count, size) in [(10_000, 8), (1_000, 32), (5_000, 32), (1_000, 64)] {
        let mut times = Vec::new();
        for smoothing in [Smoothing::None, Smoothing::Temporal] {
            let stage = require_gpu!(stage(smoothing, size));
            let (mut stage, bullets) = require_gpu!(shoot_with(stage, count, 8));
            stage.renderer.set_measuring(true);
            times.push(measure(&mut stage, &bullets, count as usize).pass_gpu);
        }
        println!("{count} | {size} | {:.3} | {:.3}", times[0], times[1]);
    }
}

fn counts(stage: &mut Stage) -> FrameCounts {
    stage.renderer.run(1).expect("a frame should render");
    stage.renderer.frame_counts()
}

// REQ-RND-067, criteria 1 and 3
#[test]
fn req_rnd_067_ten_thousand_bullets_of_eight_pictures_are_one_call_and_send_what_moved() {
    let (mut empty, _) = require_gpu!(shoot(0, 1));
    let without = counts(&mut empty);
    let (mut stage, bullets) = require_gpu!(shoot(10_000, 8));
    let still = counts(&mut stage);
    assert_eq!(still.draw_calls, without.draw_calls + 1);
    assert_eq!(still.triangles, without.triangles + 2 * 10_000);
    // While nothing moves, nothing of the sprites is sent.
    assert_eq!(still.uploaded_bytes, without.uploaded_bytes);

    // One that moves sends its row. Two far apart send two rows; two near each other send
    // what is between them too, as one piece.
    let mut moved = |moving: &[usize], frame: u32| {
        let world = stage.renderer.world_mut();
        for at in moving {
            let place = bullet(*at as u32, frame);
            *world.get_mut::<Transform>(bullets[*at]).expect("a bullet") = place;
        }
        counts(&mut stage).uploaded_bytes - without.uploaded_bytes
    };
    assert_eq!(moved(&[5_000], 1), ROW);
    assert_eq!(moved(&[10, 9_000], 2), 2 * ROW);
    assert_eq!(moved(&[10, 13], 3), 4 * ROW);
    let all: Vec<usize> = (0..10_000).collect();
    assert_eq!(moved(&all, 4), 10_000 * ROW);
    assert_eq!(moved(&[], 4), 0);
}
