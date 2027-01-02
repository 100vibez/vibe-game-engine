//! Draws a terrain alone from given eyes and measures it: `vibe-benchmark ground`
//! (REQ-RND-161).
//!
//! `vibe-benchmark ground <folder of the terrain, or none> <folder for the pictures>
//! [--size=1920x1080] [--fov=58] [--sun=<degrees aside>,<degrees high>]
//! [--without=<shadows, contact, occlusion, probes, reflections, local, bloom, smoothing>]
//! [--ground=<low, medium, high or ultra>]
//! --eye=<name>,<x>,<y>,<z>,<look x>,<look y>,<look z> ...`
//!
//! The sun stands `high` degrees over the ground, and `aside` degrees from +z towards +x.
//! Every figure goes to the standard output.

use std::time::{Duration, Instant};

use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    DirectionalLight, IndirectLight, Quality, RenderChoices, SmoothingChoice,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};
use vibe_engine::Terrain;

/// Frames that are drawn at an eye before the first one that counts.
const WARM_UP: u32 = 60;
/// Frames that count at an eye.
const FRAMES: usize = 300;
/// The shadows of the sun reach this far, in metres.
const SHADOWS_END: f32 = 300.0;

struct Eye {
    name: String,
    at: Vec3,
    look: Vec3,
}

struct Asked {
    terrain: Option<String>,
    out: String,
    size: (u32, u32),
    fov: f32,
    /// Degrees aside and high.
    sun: (f32, f32),
    /// The choices of a new project that are switched off.
    without: Vec<String>,
    /// How finely the ground is drawn (REQ-RND-162).
    ground: Quality,
    eyes: Vec<Eye>,
}

fn numbers(text: &str) -> Result<Vec<f32>, String> {
    let number = |part: &str| part.trim().parse::<f32>().map_err(|_| part.to_string());
    let all: Result<Vec<f32>, String> = text.split([',', 'x']).map(number).collect();
    all.map_err(|part| format!("'{part}' in '{text}' is not a number"))
}

fn eye(text: &str) -> Result<Eye, String> {
    let (name, rest) = text
        .split_once(',')
        .ok_or("an eye needs a name and six numbers")?;
    let [x, y, z, look_x, look_y, look_z] = numbers(rest)?[..] else {
        return Err(format!("the eye '{name}' needs six numbers"));
    };
    Ok(Eye {
        name: name.to_string(),
        at: Vec3::new(x, y, z),
        look: Vec3::new(look_x, look_y, look_z).normalize(),
    })
}

fn asked(arguments: &[String]) -> Result<Asked, String> {
    let [terrain, out, options @ ..] = arguments else {
        return Err("usage: ground <terrain folder or none> <out folder> --eye=... ...".into());
    };
    let mut asked = Asked {
        terrain: (terrain != "none").then(|| terrain.clone()),
        out: out.clone(),
        size: (1920, 1080),
        fov: 58.0,
        sun: (-99.0, 13.0),
        without: Vec::new(),
        ground: Quality::High,
        eyes: Vec::new(),
    };
    for option in options {
        if let Some(text) = option.strip_prefix("--eye=") {
            asked.eyes.push(eye(text)?);
        } else if let Some(text) = option.strip_prefix("--size=") {
            let [width, height] = numbers(text)?[..] else {
                return Err("--size needs a width and a height".into());
            };
            asked.size = (width as u32, height as u32);
        } else if let Some(text) = option.strip_prefix("--fov=") {
            asked.fov = numbers(text)?
                .first()
                .copied()
                .ok_or("--fov needs a number")?;
        } else if let Some(text) = option.strip_prefix("--sun=") {
            let [aside, high] = numbers(text)?[..] else {
                return Err("--sun needs the degrees aside and high".into());
            };
            asked.sun = (aside, high);
        } else if let Some(text) = option.strip_prefix("--without=") {
            asked.without.extend(text.split(',').map(str::to_string));
        } else if let Some(text) = option.strip_prefix("--ground=") {
            asked.ground = level(text)?;
        } else {
            return Err(format!("unknown option {option}"));
        }
    }
    Ok(asked)
}

/// The level of a name.
fn level(name: &str) -> Result<Quality, String> {
    match name {
        "low" => Ok(Quality::Low),
        "medium" => Ok(Quality::Medium),
        "high" => Ok(Quality::High),
        "ultra" => Ok(Quality::Ultra),
        _ => Err(format!("--ground does not know '{name}'")),
    }
}

/// The choices of a new project without those that were switched off.
fn choices(without: &[String]) -> Result<RenderChoices, String> {
    let mut choices = RenderChoices::for_new_project();
    for name in without {
        match name.as_str() {
            "shadows" => choices.sun_shadows = Quality::Off,
            "contact" => choices.contact_shadows = false,
            "occlusion" => choices.ambient_occlusion = Quality::Off,
            "probes" => choices.indirect_light = IndirectLight::SkyOnly,
            "reflections" => choices.reflections = Quality::Off,
            "local" => choices.local_exposure = false,
            "bloom" => choices.bloom = false,
            "smoothing" => choices.smoothing = SmoothingChoice::Off,
            _ => return Err(format!("--without does not know '{name}'")),
        }
    }
    Ok(choices)
}

/// The direction towards the sun.
fn towards_sun((aside, high): (f32, f32)) -> Vec3 {
    let (aside, high) = (aside.to_radians(), high.to_radians());
    Vec3::new(
        high.cos() * aside.sin(),
        high.sin(),
        high.cos() * aside.cos(),
    )
}

fn document(asked: &Asked) -> SceneDocument {
    let mut document = SceneDocument::new("ground");
    let _ = document
        .spawn("Camera")
        .camera_perspective(asked.fov)
        .build();
    let sun = DirectionalLight::new(-towards_sun(asked.sun), Vec3::ONE)
        .with_intensity(3.0)
        .with_shadows(true)
        .with_shadow_distance(SHADOWS_END);
    let _ = document
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    if let Some(folder) = &asked.terrain {
        let terrain = Terrain::new(folder);
        let _ = document
            .spawn("Ground")
            .component("Terrain", &terrain)
            .build();
    }
    document
}

/// The memory of this process that is in use and the most that was, in megabytes.
fn memory() -> (f64, f64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        let line = status.lines().find(|line| line.starts_with(name));
        let number = line.and_then(|line| line.split_whitespace().nth(1));
        number.and_then(|kb| kb.parse::<f64>().ok()).unwrap_or(0.0) / 1024.0
    };
    (field("VmRSS:"), field("VmHWM:"))
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

fn measure(renderer: &mut HeadlessRenderer, eye: &Eye, out: &str) -> Result<(), String> {
    let view = look_at_mat4(eye.at, eye.at + eye.look, Vec3::Y);
    renderer.move_camera(eye.at, Quat::from_mat4(&view.inverse()));
    renderer.run(WARM_UP)?;
    // Each frame is waited for, so that its time is known.
    let mut times = Vec::with_capacity(FRAMES);
    for _ in 0..FRAMES {
        let start = Instant::now();
        renderer.run(1)?;
        times.push(start.elapsed());
    }
    times.sort();
    let counts = renderer.frame_counts();
    println!(
        "eye {}: frame median {:.3} ms, 95 of 100 under {:.3} ms, most {:.3} ms; {} draws, {} triangles, of them the camera {} and {}",
        eye.name,
        ms(times[FRAMES / 2]),
        ms(times[FRAMES * 95 / 100]),
        ms(times[FRAMES - 1]),
        counts.draw_calls,
        counts.triangles,
        counts.camera.draw_calls,
        counts.camera.triangles,
    );
    let passes = renderer.measure_passes()?;
    let named: Vec<_> = passes
        .iter()
        .map(|pass| format!("{} {:.3}", pass.name, ms(pass.total)))
        .collect();
    println!(
        "eye {}: passes in ms, one by one: {}",
        eye.name,
        named.join(", ")
    );
    let picture = renderer.render(1)?;
    let path = std::path::Path::new(out).join(format!("{}.png", eye.name));
    picture
        .save(&path)
        .map_err(|err| format!("{}: {err}", path.display()))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let asked = asked(arguments)?;
    std::fs::create_dir_all(&asked.out).map_err(|err| format!("{}: {err}", asked.out))?;
    let before = memory();
    let start = Instant::now();
    let mut choices = choices(&asked.without)?;
    choices.terrain = asked.ground;
    let config = choices.config();
    let (width, height) = asked.size;
    let mut renderer = HeadlessRenderer::new(document(&asked), config, width, height)?;
    renderer.run(1)?;
    let after = memory();
    println!("gpu: {}", renderer.gpu());
    println!(
        "terrain: {}; {width} by {height}, {} degrees high; sun towards {:?}; the choices of a new project without {:?}, the ground {:?}",
        asked.terrain.as_deref().unwrap_or("none"),
        asked.fov,
        towards_sun(asked.sun).to_array(),
        asked.without,
        asked.ground,
    );
    println!(
        "to the first frame: {:.0} ms; memory of the process {:.1} MB before and {:.1} MB after, at most {:.1} MB; maps of the terrain on the GPU {:.1} MB",
        ms(start.elapsed()),
        before.0,
        after.0,
        after.1,
        renderer.terrain_memory() as f64 / 1e6,
    );
    for eye in &asked.eyes {
        measure(&mut renderer, eye, &asked.out)?;
    }
    let end = memory();
    println!(
        "at the end: memory of the process {:.1} MB, at most {:.1} MB",
        end.0, end.1
    );
    Ok(())
}
