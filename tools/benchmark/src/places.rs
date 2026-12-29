//! What many small things cost that draw nothing (issue #1622).
//!
//!   vibe-benchmark places [<count>...]
//!
//! The things stand far behind the camera, beyond the shadows of the sun, so no pass draws a
//! triangle of them and the picture is the same for every count. What a frame takes longer with
//! more of them is the work that each one gives the CPU.

use std::time::{Duration, Instant};

use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Material, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::scenes::{self, Scene};

/// The counts that are measured when none is named.
const COUNTS: [u32; 4] = [0, 3_000, 10_000, 30_000];
/// Frames that are drawn before the first one that counts.
const WARM_UP: u32 = 120;
/// Frames that count.
const FRAMES: u32 = 300;
/// How far behind the camera the first of the things stands, in metres.
const BEHIND: f32 = 600.0;

/// Measures each count and prints a row for it.
pub fn run(arguments: &[String]) -> Result<(), String> {
    let named: Result<Vec<u32>, _> = arguments.iter().map(|count| count.parse()).collect();
    let counts = named.map_err(|err| format!("a count is not a number: {err}"))?;
    let counts = if counts.is_empty() {
        COUNTS.to_vec()
    } else {
        counts
    };
    println!("things | frame, middle | steps on the CPU | passes on the CPU | draws | triangles");
    for count in counts {
        let row = measure(count)?;
        println!(
            "{count:>6} | {:>8.3} ms | {:>8.3} ms | {:>8.3} ms | {:>5} | {}",
            row.frame, row.steps, row.passes, row.draws, row.triangles
        );
    }
    Ok(())
}

/// What one count costs.
struct Row {
    /// The middle frame of those that count, in milliseconds.
    frame: f64,
    /// The steps before the passes, mean of the frames, in milliseconds.
    steps: f64,
    /// What the CPU takes to record the passes, mean of the frames, in milliseconds.
    passes: f64,
    draws: u64,
    triangles: u64,
}

/// A floor in front of the camera and `count` small boxes behind it.
fn scene(count: u32) -> Scene {
    let path = vec![(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 1.0, -10.0)); 2];
    let mut scene = scenes::new("places", 60.0, path);
    let floor = Material::from_rgb(0.4, 0.4, 0.4);
    let plane = scene.document.spawn_plane().scale(60.0, 1.0, 60.0);
    let _ = plane.position(0.0, 0.0, -20.0).material(floor).build();
    let green = Material {
        base_color: Vec4::new(0.2, 0.5, 0.2, 1.0),
        ..Default::default()
    };
    let side = f64::from(count).sqrt().ceil() as u32;
    for i in 0..count {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        let place = Vec3::new(x - side as f32 * 0.5, 0.15, BEHIND + z);
        let thing = scene.document.spawn_cube().position_vec(place);
        let _ = thing.scale(0.3, 0.3, 0.3).material(green.clone()).build();
    }
    scene
}

fn measure(count: u32) -> Result<Row, String> {
    let scene = scene(count);
    let mut renderer = HeadlessRenderer::new(scene.document, RenderConfig::default(), 1920, 1080)?;
    let (position, rotation) = scenes::camera_at(&scene.path, 0.0);
    renderer.move_camera(position, rotation);
    renderer.run(WARM_UP)?;
    renderer.set_measuring(true);
    let mut frames = Vec::new();
    let (mut steps, mut passes) = (Duration::ZERO, Duration::ZERO);
    for _ in 0..FRAMES {
        let start = Instant::now();
        renderer.run(1)?;
        frames.push(start.elapsed());
        if let Some(times) = renderer.frame_times() {
            steps += times.steps.iter().map(|step| step.cpu).sum::<Duration>();
            passes += times.passes.iter().map(|pass| pass.cpu).sum::<Duration>();
        }
    }
    frames.sort_unstable();
    let counts = renderer.frame_counts();
    let mean = |sum: Duration| sum.as_secs_f64() * 1000.0 / f64::from(FRAMES);
    Ok(Row {
        frame: frames[frames.len() / 2].as_secs_f64() * 1000.0,
        steps: mean(steps),
        passes: mean(passes),
        draws: counts.draw_calls,
        triangles: counts.triangles,
    })
}
