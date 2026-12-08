//! Compares pictures of the engine with path-traced ones (REQ-RND-019).
//!
//! See the `README.md` of this tool.

mod compare;
mod cycles;
mod engine;
mod flip;
mod motion;
mod picture;
mod report;
mod scenes;
mod textures;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use report::Entry;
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
    if let [command, encoders @ ..] = names {
        if command == "textures" {
            return textures::run(sponza, encoders);
        }
    }
    let scenes = scenes::all(sponza);
    if names == ["list"] {
        for scene in &scenes {
            println!("{:<18} {}", scene.name, scene.purpose);
        }
        return Ok(());
    }
    if let [command, name] = names {
        if command == "motion" {
            let scene = scenes.iter().find(|s| s.name == *name);
            let scene = scene
                .ok_or_else(|| format!("there is no scene '{name}'. Use 'list' to see all"))?;
            println!("| Way | Mean FLIP | Worst frame |\n|---|---|---|");
            for result in motion::run(scene)? {
                println!(
                    "| {} | {:.4} | {:.4} |",
                    result.name,
                    result.mean(),
                    result.worst()
                );
            }
            return Ok(());
        }
    }
    if let [command, name, file] = names {
        if command == "picture" {
            let scene = scenes.iter().find(|s| s.name == *name);
            let scene = scene
                .ok_or_else(|| format!("there is no scene '{name}'. Use 'list' to see all"))?;
            println!(
                "{}",
                picture::run(scene, Path::new(file), Path::new("target/reference"))?
            );
            return Ok(());
        }
    }
    if let Some(name) = names.iter().find(|n| !scenes.iter().any(|s| s.name == **n)) {
        return Err(format!("there is no scene '{name}'. Use 'list' to see all"));
    }

    println!("Checking the path tracer with known answers ...");
    let folder = PathBuf::from("target/reference");
    let check = cycles::check(&folder.join("cache"))?;
    println!("{check}\n");

    let mut entries = Vec::new();
    for scene in &scenes {
        if names.is_empty() || names.iter().any(|name| name == scene.name) {
            let entry = compare_scene(scene, &folder)?;
            println!("{}", entry.row());
            entries.push(entry);
        }
    }
    let page = report::write(&folder, &check, &entries)?;
    println!("\nReport: {}", page.display());
    Ok(())
}

/// Draws a scene with both renderers, and saves the picture of their difference.
fn compare_scene<'a>(scene: &'a Scene, folder: &Path) -> Result<Entry<'a>, String> {
    let reference = cycles::draw(scene, &folder.join("cache"))?;
    let engine = engine::draw(scene)?;
    compare::picture(&reference.image, &engine)
        .save(folder.join(format!("{}.png", scene.name)))
        .map_err(|err| err.to_string())?;
    Ok(Entry {
        scene,
        difference: compare::difference(&reference.image, &engine),
        seen: compare::seen(scene.part, &reference.image, &engine),
        noise: reference.noise,
        known: compare::known(scene, &reference.image, &engine),
    })
}
