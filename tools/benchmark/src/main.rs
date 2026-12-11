//! Measures how fast the engine draws fixed scenes (REQ-RND-015).
//!
//! See the `README.md` of this tool.

mod counts;
mod materials;
mod options;
mod pictures;
mod report;
mod same;
mod scenes;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use counts::Counts;
use options::Options;
use report::{Pass, Report, Run};
use scenes::Scene;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, ContactShadowSettings, ContactShadows, Exposure,
    IndirectLight, LampShadows, Occlusion, QualityTier, Reflections, RenderConfig, Smoothing,
    SunShadows, Surface,
};

/// Path of the glTF file of Intel Sponza.
const SPONZA: &str = "VIBE_SPONZA";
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
    match arguments {
        [command] if command == "counts" => return counts::check(None),
        [command, check, expected] if command == "counts" && check == "--check" => {
            return counts::check(Some(expected));
        }
        [command, folder] if command == "pictures" => {
            return pictures::write(folder, std::env::var(SPONZA).ok());
        }
        [command, before, after] if command == "same" => {
            return same::compare(before, after, same::Limit::Equal);
        }
        [command, before, after, limit] if command == "same" && limit == "--shader" => {
            return same::compare(before, after, same::Limit::Shader);
        }
        _ => {}
    }
    let options = Options::read(arguments)?;
    if options.first_start {
        options.forget_textures()?;
    }
    let sponza = std::env::var(SPONZA).ok();
    if sponza.is_none() {
        eprintln!(
            "Sponza is left out. Run `python3 scripts/fetch_sponza.py` and set {SPONZA} as it prints."
        );
    }
    let mut report = Report::new(1920, 1080, options.lighting, options.encoder);
    for scene in scenes::all(sponza)? {
        if options.scenes.is_empty() || options.scenes.iter().any(|name| name == scene.name) {
            let run = measure(scene, &options, &mut report)?;
            run.print();
            report.runs.push(run);
        }
    }
    let path = report.save()?;
    println!("Report: {}", path.display());
    Ok(())
}

/// Everything is on, as in a game with the default quality: shadows of the high tier, ambient
/// occlusion and reflections of the medium tier, and the defaults of the rest.
fn config(surface: Surface) -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        contact_shadows: ContactShadows::ScreenSpace(ContactShadowSettings::default()),
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        indirect_light: IndirectLight::Probes,
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        bloom: Bloom::Glow(BloomSettings::default()),
        exposure: Exposure::Adapting(AutoExposure::default()),
        smoothing: Smoothing::Temporal,
        surface,
        ..Default::default()
    }
}

fn measure(scene: Scene, options: &Options, report: &mut Report) -> Result<Run, String> {
    let start = Instant::now();
    let mut renderer = HeadlessRenderer::with_textures(
        scene.document,
        config(options.surface),
        &options.textures,
        report.width,
        report.height,
    )?;
    report.gpu = renderer.gpu();
    renderer.run(1)?;
    let load = start.elapsed();
    let first_frame = Counts::from(renderer.frame_counts());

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
    let mut frame_counts = Counts::default();
    for i in 0..FRAMES {
        let start = Instant::now();
        frame(i as f32 / (FRAMES - 1) as f32, &mut renderer);
        renderer.run(1)?;
        times.push(start.elapsed());
        frame_counts += Counts::from(renderer.frame_counts());
    }

    let passes = measure_passes(&scene.path, &mut renderer)?;
    let mut run = Run::new(scene.name, load, &times, passes);
    run.texture_mb = renderer.texture_memory() as f64 / 1e6;
    run.texture_ms = renderer.texture_time().as_secs_f64() * 1000.0;
    run.first_frame = first_frame;
    run.frame_counts = frame_counts;
    Ok(run)
}

/// The average time of each pass, measured one by one along the path.
fn measure_passes(
    path: &scenes::Path,
    renderer: &mut HeadlessRenderer,
) -> Result<Vec<Pass>, String> {
    let mut passes: Vec<(String, Vec<Duration>)> = Vec::new();
    for i in 0..PASS_FRAMES {
        let (position, rotation) = scenes::camera_at(path, i as f32 / (PASS_FRAMES - 1) as f32);
        renderer.move_camera(position, rotation);
        for (index, pass) in renderer.measure_passes()?.into_iter().enumerate() {
            if i == 0 {
                passes.push((pass.name, Vec::new()));
            }
            passes[index].1.push(pass.total);
        }
    }
    Ok(passes
        .into_iter()
        .map(|(name, times)| Pass {
            name,
            ms: times.iter().sum::<Duration>().as_secs_f64() * 1000.0 / times.len() as f64,
        })
        .collect())
}
