//! Measures how fast the engine draws fixed scenes (REQ-RND-015).
//!
//! See the `README.md` of this tool.

mod report;
mod scenes;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use report::{Pass, Report, Run};
use scenes::Scene;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{PipelineTemplate, RenderPipelineConfig};

/// Path of the glTF file of Intel Sponza.
const SPONZA: &str = "VIBE_SPONZA";
/// Argument for lighting solid objects while they are drawn.
const FORWARD: &str = "--forward";
/// Frames that are drawn before the first one that counts.
const WARM_UP: u32 = 450;
/// Frames that count.
const FRAMES: u32 = 300;
/// Frames whose passes are measured one by one.
const PASS_FRAMES: u32 = 20;

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    if let [command, before, after] = arguments {
        if command == "compare" {
            return report::compare(before, after);
        }
    }
    let (options, names): (Vec<_>, Vec<_>) =
        arguments.iter().partition(|text| text.starts_with("--"));
    if let Some(unknown) = options.iter().find(|option| **option != FORWARD) {
        return Err(format!("unknown option {unknown}"));
    }
    let (template, lighting) = if options.is_empty() {
        (PipelineTemplate::Deferred, "deferred")
    } else {
        (PipelineTemplate::ForwardPlus, "forward")
    };
    let sponza = std::env::var(SPONZA).ok();
    if sponza.is_none() {
        eprintln!("Sponza is left out. Set {SPONZA} to the path of its .gltf file.");
    }
    let mut report = Report::new(1920, 1080, lighting);
    for scene in scenes::all(sponza) {
        if names.is_empty() || names.iter().any(|name| *name == scene.name) {
            let run = measure(scene, template, &mut report)?;
            run.print();
            report.runs.push(run);
        }
    }
    let path = report.save()?;
    println!("Report: {}", path.display());
    Ok(())
}

/// Everything is on, as in a game with the default quality.
fn config(template: PipelineTemplate) -> RenderPipelineConfig {
    let mut config = RenderPipelineConfig {
        template,
        ..Default::default()
    };
    config.features.shadows = true;
    config.features.contact_shadows = true;
    config.features.ssao = true;
    config.features.indirect_light = true;
    config.features.ssr = true;
    config.features.bloom = true;
    config.features.auto_exposure = true;
    config.features.taa = true;
    config
}

fn measure(scene: Scene, template: PipelineTemplate, report: &mut Report) -> Result<Run, String> {
    let start = Instant::now();
    let mut renderer = HeadlessRenderer::new(
        scene.document,
        config(template),
        report.width,
        report.height,
    )?;
    report.gpu = renderer.gpu();
    renderer.run(1)?;
    let load = start.elapsed();

    let frame = |part: f32, renderer: &mut HeadlessRenderer| {
        let (position, rotation) = scenes::camera_at(&scene.path, part);
        renderer.move_camera(position, rotation);
    };
    for _ in 0..WARM_UP {
        frame(0.0, &mut renderer);
        renderer.run(1)?;
    }

    // Each frame is waited for, so that its time is known. A game does not wait,
    // and the CPU and the GPU work side by side.
    let mut times = Vec::new();
    for i in 0..FRAMES {
        let start = Instant::now();
        frame(i as f32 / (FRAMES - 1) as f32, &mut renderer);
        renderer.run(1)?;
        times.push(start.elapsed());
    }

    let mut passes: Vec<(String, Vec<Duration>)> = Vec::new();
    for i in 0..PASS_FRAMES {
        frame(i as f32 / (PASS_FRAMES - 1) as f32, &mut renderer);
        for (index, pass) in renderer.measure_passes()?.into_iter().enumerate() {
            if i == 0 {
                passes.push((pass.name, Vec::new()));
            }
            passes[index].1.push(pass.total);
        }
    }
    let passes = passes
        .into_iter()
        .map(|(name, times)| Pass {
            name,
            ms: times.iter().sum::<Duration>().as_secs_f64() * 1000.0 / times.len() as f64,
        })
        .collect();
    Ok(Run::new(scene.name, load, &times, passes))
}
