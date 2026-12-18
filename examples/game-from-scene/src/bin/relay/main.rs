//! Explore the manual's opening scene. Run with `--prepare` to make the editor project only.
mod scene;
mod viewer;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};
use vibe_engine::assets::project::{project_beside_program, Project};
use vibe_engine::prelude::*;
use vibe_engine::renderer::{Quality, RenderChoices, SmoothingChoice};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    env_logger::init();
    let argument = env::args_os().nth(1);
    let prepare = argument.as_deref() == Some(std::ffi::OsStr::new("--prepare"));
    let folder = if prepare {
        None
    } else {
        argument.map(PathBuf::from).or_else(project_beside_program)
    };
    let folder = match folder {
        Some(path) => path,
        None => prepare_project(Path::new(env!("CARGO_MANIFEST_DIR")))?,
    };
    let project = Project::open(&folder)?;
    if prepare {
        println!("Open {} in the editor", project.file().display());
    } else {
        Game::new()
            .project(project)
            .window_size(1600, 900)
            .plugin(FlyCameraPlugin)
            .plugin(viewer::Relay)
            .run();
    }
    Ok(())
}

// Keep the editable project outside target. Never replace an existing project or its assets.
fn prepare_project(parent: &Path) -> Result<PathBuf> {
    let destination = parent.join("Relay");
    if destination.exists() {
        return Ok(destination);
    }
    let staging = parent.join(format!(".relay-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let result = generate(&staging).and_then(|()| Ok(fs::rename(&staging, &destination)?));
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result?;
    Ok(destination)
}

fn generate(folder: &Path) -> Result<()> {
    let content = folder.join("Content");
    fs::create_dir_all(content.join("Scenes"))?;
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bin/relay/terrain.mjs");
    let status = Command::new("node")
        .arg(script)
        .current_dir(&content)
        .status()
        .map_err(|error| format!("Generating Relay terrain needs Node.js: {error}"))?;
    if !status.success() {
        return Err(format!("Terrain generator exited with {status}").into());
    }
    scene::ridge("Content/ridge.gltf").save(content.join("Scenes/Relay.vscene"))?;
    vibe_engine::write_render_choices(&folder.join("Config/Rendering.json"), &settings())?;
    fs::write(
        folder.join("Relay.vproject"),
        include_str!("Relay.vproject.in"),
    )?;
    Ok(())
}

fn settings() -> RenderChoices {
    RenderChoices {
        sun_shadows: Quality::High,
        ambient_occlusion: Quality::Medium,
        reflections: Quality::High,
        bloom: true,
        smoothing: SmoothingChoice::Temporal,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests;
