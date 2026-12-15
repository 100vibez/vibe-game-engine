//! What sprites that face the camera cost: a forest of 10,000 trees in perspective
//! (REQ-RND-068, ADR-0106).

use std::time::Instant;

use super::stage::*;
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{RenderConfig, Smoothing, Sprite, SpriteFacing};

const TREES: u32 = 10_000;

/// How the trees are turned to the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Turned {
    /// Not at all: they face +Z.
    Not,
    /// By the shader, with [`SpriteFacing::CameraUpright`].
    ByShader,
    /// By the game, which turns each entity around Y in every frame: the rows change as they
    /// would if the extraction turned them.
    ByGame,
}

/// How the camera moves in each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Moves {
    Not,
    /// Forwards, without turning: the order of the trees stays.
    Forwards,
    /// It turns where it is: the order of the trees changes.
    Turning,
}

/// A forest of 100 × 100 trees of 1 × 2 units, 0.5 to 1.5 units apart.
fn forest(turned: Turned) -> Option<(Stage, Vec<Entity>)> {
    let tree = picture(16, 32, |x, y| {
        [40, 120 + (x * 7 % 60) as u8, 30, 255 * (y > 2) as u8]
    });
    let config = RenderConfig {
        smoothing: Smoothing::None,
        ..plain()
    };
    let mut stage = Stage::with(View::Deep, &[("tree.png", tree)], &config)?;
    let facing = match turned {
        Turned::ByShader => SpriteFacing::CameraUpright,
        Turned::Not | Turned::ByGame => SpriteFacing::Entity,
    };
    let sprite = Sprite::new("tree.png")
        .with_pixels_per_unit(16.0)
        .with_anchor([0.5, 1.0])
        .with_facing(facing);
    let trees = (0..TREES).map(|index| {
        let mixed = |factor: u32| (index.wrapping_mul(factor) % 1009) as f32 / 1009.0;
        let (column, row) = ((index % 100) as f32, (index / 100) as f32);
        let place = Vec3::new(column + mixed(37) - 50.0, 0.0, -row - mixed(101));
        stage.add(sprite.clone(), Transform::from_position(place))
    });
    let trees = trees.collect();
    Some((stage, trees))
}

/// The place of the camera in a frame, and its turn around Y.
fn camera(moves: Moves, frame: u32) -> (Vec3, f32) {
    let (forwards, turn) = match moves {
        Moves::Not => (0.0, 0.0),
        Moves::Forwards => (frame as f32 * 0.05, 0.0),
        Moves::Turning => (0.0, frame as f32 * 0.003),
    };
    (Vec3::new(0.0, 3.0, 12.0 - forwards), turn)
}

/// The medians of 100 frames, in milliseconds: reading the world, preparing the frame, the
/// pass on the CPU and on the GPU, and the whole frame; and the KB that a frame sends.
fn measure(stage: &mut Stage, trees: &[Entity], (turned, moves): (Turned, Moves)) -> [f64; 6] {
    let mut columns: [Vec<f64>; 6] = Default::default();
    for frame in 0..140u32 {
        let (eye, yaw) = camera(moves, frame);
        let world = stage.renderer.world_mut();
        if turned == Turned::ByGame {
            // Turned around Y as the camera is, as CameraUpright turns them.
            for tree in trees {
                let mut place = world.get_mut::<Transform>(*tree).expect("a tree");
                place.rotation = Quat::from_rotation_y(yaw);
            }
        }
        let looking_down = Quat::from_rotation_x(-0.15);
        stage
            .renderer
            .move_camera(eye, Quat::from_rotation_y(yaw) * looking_down);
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
            stage.renderer.frame_counts().uploaded_bytes as f64 / 1024.0,
        ];
        columns.iter_mut().zip(values).for_each(|(c, v)| c.push(v));
    }
    columns.map(|mut values| {
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    })
}

/// How long frames with 10,000 trees take, turned to the camera by the shader, by the game or
/// not at all, while the camera stands, goes forwards or turns. A measurement, not a check.
/// Run it with `cargo test --release -p vibe-engine --all-features --test render_features --
/// --ignored --nocapture facing_trees`.
#[test]
#[ignore = "a measurement"]
fn time_of_facing_trees() {
    println!("turned | camera | sent KB | read | prepare | pass CPU | pass GPU | frame (ms)");
    for moves in [Moves::Not, Moves::Forwards, Moves::Turning] {
        for turned in [Turned::Not, Turned::ByShader, Turned::ByGame] {
            let (mut stage, trees) = require_gpu!(forest(turned));
            stage.renderer.run(3).expect("frames should render");
            stage.renderer.set_measuring(true);
            let [read, prepare, pass_cpu, pass_gpu, frame, sent] =
                measure(&mut stage, &trees, (turned, moves));
            println!(
                "{turned:?} | {moves:?} | {sent:.0} | {read:.3} | {prepare:.3} | {pass_cpu:.3} | \
                 {pass_gpu:.3} | {frame:.3}"
            );
        }
    }
}
