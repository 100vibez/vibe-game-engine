//! Compares pictures of the engine with path-traced ones (REQ-RND-019).
//!
//! See the `README.md` of this tool.

mod compare;
mod cycles;
mod engine;
mod scenes;

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use scenes::Scene;

/// Path of the glTF file of Intel Sponza.
const SPONZA: &str = "VIBE_SPONZA";

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(names: &[String]) -> Result<(), String> {
    let sponza = std::env::var(SPONZA).ok();
    if sponza.is_none() {
        eprintln!("Sponza is left out. Set {SPONZA} to the path of its .gltf file.");
    }
    let scenes = scenes::all(sponza);
    if names == ["list"] {
        for scene in &scenes {
            println!("{:<18} {}", scene.name, scene.purpose);
        }
        return Ok(());
    }
    if let Some(name) = names.iter().find(|n| !scenes.iter().any(|s| s.name == **n)) {
        return Err(format!("there is no scene '{name}'. Use 'list' to see all"));
    }

    println!("Checking the path tracer with known answers ...");
    let check = cycles::check()?;
    println!("{check}\n");

    let folder = PathBuf::from("target/reference");
    let mut report = format!(
        "# Comparison with a path-traced reference\n\n```text\n{check}\n```\n\n\
         | Scene | Brightness | Mean difference | Squared error | Noise of the reference |\n\
         |---|---|---|---|---|\n"
    );
    let mut details = String::new();
    for scene in &scenes {
        if names.is_empty() || names.iter().any(|name| name == scene.name) {
            let (row, detail) = compare_scene(scene, &folder)?;
            println!("{row}");
            let _ = writeln!(report, "{row}");
            details.push_str(&detail);
        }
    }
    report.push_str(&details);
    let path = folder.join("report.md");
    std::fs::write(&path, report).map_err(|err| err.to_string())?;
    println!("\nReport: {}", path.display());
    Ok(())
}

/// Draws a scene with both renderers. Returns its row in the table, and what is
/// known about it.
fn compare_scene(scene: &Scene, folder: &Path) -> Result<(String, String), String> {
    let reference = cycles::draw(scene, &folder.join("cache"))?;
    let engine = engine::draw(scene)?;
    let difference = compare::difference(&reference.image, &engine);
    let picture = format!("{}.png", scene.name);
    compare::picture(&reference.image, &engine)
        .save(folder.join(&picture))
        .map_err(|err| err.to_string())?;

    let row = format!(
        "| {} | {:.1}% | {:.1}% | {:.4} | {:.2}% |",
        scene.name,
        difference.brightness * 100.0,
        difference.mean * 100.0,
        difference.squared,
        reference.noise * 100.0,
    );
    let mut detail = format!("\n## {}\n\n{}.\n\n", scene.name, scene.purpose);
    let results = compare::known(scene, &reference.image, &engine);
    if !results.is_empty() {
        detail.push_str("| Place | Known | Path tracer | Engine |\n|---|---|---|---|\n");
        for (known, result) in scene.known.iter().zip(results) {
            let _ = writeln!(
                detail,
                "| {:?}: {} | {:.3} | {:.3} | {:.3} |",
                known.place, known.reason, result.expected, result.reference, result.engine
            );
        }
        detail.push('\n');
    }
    let _ = writeln!(
        detail,
        "From top to bottom: path tracer, engine, difference. Red is too bright, blue is too \
         dark.\n\n![{0}]({picture})",
        scene.name
    );
    Ok((row, detail))
}
