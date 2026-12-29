//! What many small things cost, as entities and as the places of one entity (REQ-RND-158).
//!
//! ```text
//! vibe-benchmark places [--seen] [<count>...]
//! ```
//!
//! Without `--seen` the things stand far behind the camera, beyond the shadows of the sun, so
//! no pass draws a triangle of them and the picture is the same for every count. What a frame
//! takes longer with more of them is the work that each one gives the CPU. With `--seen` they
//! stand in front of the camera and both forms draw the same triangles.

use std::time::{Duration, Instant};

use vibe_engine::core::Transform;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Material, Mesh, Place, Places, PrimitiveType, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::scenes;

/// The counts that are measured when none is named.
const COUNTS: [u32; 4] = [0, 3_000, 10_000, 30_000];
/// Frames that are drawn before the first one that counts.
const WARM_UP: u32 = 120;
/// Frames that count.
const FRAMES: u32 = 300;
/// How far behind the camera the first of the things stands when none is to be seen, in
/// metres, and how far in front of it otherwise.
const BEHIND: f32 = 600.0;
const IN_FRONT: f32 = -8.0;
/// The side of each thing, in metres.
const SIDE: f32 = 0.3;

/// How the things are in the world.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// An entity for each.
    Entities,
    /// One entity with a place for each.
    Places,
}

/// Measures each count in both forms and prints a row for each.
pub fn run(arguments: &[String]) -> Result<(), String> {
    let seen = arguments.first().is_some_and(|first| first == "--seen");
    let named = arguments[usize::from(seen)..].iter();
    let named: Result<Vec<u32>, _> = named.map(|count| count.parse()).collect();
    let counts = named.map_err(|err| format!("a count is not a number: {err}"))?;
    let counts = if counts.is_empty() {
        COUNTS.to_vec()
    } else {
        counts
    };
    println!("things | as       | frame, middle | steps on the CPU | passes on the CPU | draws | triangles");
    for count in counts {
        for (name, form) in [("entities", Form::Entities), ("places", Form::Places)] {
            let row = measure(count, form, seen)?;
            println!(
                "{count:>6} | {name:<8} | {:>10.3} ms | {:>13.3} ms | {:>14.3} ms | {:>5} | {}",
                row.frame, row.steps, row.passes, row.draws, row.triangles
            );
        }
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

/// Where each of `count` things stands: a square with a metre between two of them.
fn spots(count: u32, seen: bool) -> impl Iterator<Item = Vec3> {
    let side = f64::from(count).sqrt().ceil() as u32;
    let (first, away) = if seen {
        (IN_FRONT, -1.0)
    } else {
        (BEHIND, 1.0)
    };
    (0..count).map(move |i| {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        Vec3::new(x - side as f32 * 0.5, SIDE * 0.5, first + away * z)
    })
}

/// A floor in front of the camera, and `count` small boxes.
fn renderer(count: u32, form: Form, seen: bool) -> Result<HeadlessRenderer, String> {
    let path = vec![(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 1.0, -10.0)); 2];
    let mut scene = scenes::new("places", 60.0, path);
    let floor = Material::from_rgb(0.4, 0.4, 0.4);
    let plane = scene.document.spawn_plane().scale(60.0, 1.0, 60.0);
    let _ = plane.position(0.0, 0.0, -20.0).material(floor).build();
    let mut renderer = HeadlessRenderer::new(scene.document, RenderConfig::default(), 1920, 1080)?;
    let (position, rotation) = scenes::camera_at(&scene.path, 0.0);
    renderer.move_camera(position, rotation);
    let green = Material {
        base_color: Vec4::new(0.2, 0.5, 0.2, 1.0),
        ..Default::default()
    };
    let cube = || Mesh::primitive(PrimitiveType::Cube);
    let world = renderer.world_mut();
    match form {
        Form::Entities => {
            for spot in spots(count, seen) {
                let at = Transform {
                    position: spot,
                    scale: Vec3::splat(SIDE),
                    ..Transform::default()
                };
                world.spawn((at, cube(), green.clone()));
            }
        }
        Form::Places => {
            let place = |position| Place {
                scale: SIDE,
                ..Place::at(position)
            };
            let places = Places::new(spots(count, seen).map(place));
            world.spawn((Transform::default(), cube(), green, places));
        }
    }
    Ok(renderer)
}

fn measure(count: u32, form: Form, seen: bool) -> Result<Row, String> {
    let mut renderer = renderer(count, form, seen)?;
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
