//! Compares pictures of the engine with path-traced ones (REQ-RND-019).
//!
//! See the `README.md` of this tool.

mod compare;
mod cycles;
mod engine;
mod flip;
mod highlights;
mod motion;
mod picture;
mod report;
mod scenes;
mod still;
mod textures;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use report::Entry;
use scenes::Scene;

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
    let sponza = sponza_viewer::model()
        .map_err(|err| eprintln!("The scenes with Sponza are left out. {err}"))
        .ok();
    if let [command, encoders @ ..] = names {
        if command == "textures" {
            return textures::run(sponza, encoders);
        }
    }
    if names == ["highlights"] {
        return highlights::run();
    }
    if names == ["highlights", "limits"] {
        return highlights::check_engine();
    }
    if names == ["highlights", "candidates"] {
        return highlights::compare_candidates();
    }
    let scenes = scenes::all(sponza);
    if names == ["list"] {
        for scene in &scenes {
            println!("{:<18} {}", scene.name, scene.purpose);
        }
        return Ok(());
    }
    if let Some(done) = command(names, &scenes) {
        return done;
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

/// The commands that work on one scene: `motion <scene>`, `still <scene>` and
/// `picture <scene> <file>`.
fn command(names: &[String], scenes: &[Scene]) -> Option<Result<(), String>> {
    let (command, name) = (names.first()?, names.get(1)?);
    let scene = scenes.iter().find(|s| s.name == *name);
    let Some(scene) = scene else {
        return Some(Err(format!(
            "there is no scene '{name}'. Use 'list' to see all"
        )));
    };
    match (command.as_str(), names.get(2)) {
        ("motion", None) => Some(motion::run(scene).map(|results| {
            println!("| Way | Mean FLIP | Worst frame |\n|---|---|---|");
            for result in results {
                println!(
                    "| {} | {:.4} | {:.4} |",
                    result.name,
                    result.mean(),
                    result.worst()
                );
            }
        })),
        ("still", None) => Some(still::run(scene).map(|results| {
            println!("| Reference | TAA | No anti-aliasing | TAA / none |\n|---|---|---|---|");
            for errors in results {
                let (name, taa, none) = (errors.reference, errors.temporal, errors.none);
                println!("| {name} | {taa:.6} | {none:.6} | {:.2} |", taa / none);
            }
        })),
        ("picture", Some(file)) => Some(
            picture::run(scene, Path::new(file), Path::new("target/reference"))
                .map(|row| println!("{row}")),
        ),
        _ => None,
    }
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
