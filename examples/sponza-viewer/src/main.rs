//! Shows the reference scene, Intel Sponza, in a window (REQ-RND-016).
//!
//! See the `README.md` of this example for the keys.

mod average;
mod effects;
mod pictures;
mod viewer;

use std::process::ExitCode;

use sponza_viewer::{CAMERAS, CREDITS};
use vibe_engine::prelude::*;

const USAGE: &str = "usage: sponza-viewer                    opens a window
       sponza-viewer pictures <folder>  draws the view of each camera of the file";

fn main() -> ExitCode {
    let filter = env_logger::Env::default().default_filter_or("warn");
    env_logger::Builder::from_env(filter).init();
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        [] => show(&sponza_viewer::model()?),
        ["pictures", folder] => pictures::write(folder, &sponza_viewer::model()?)?,
        _ => return Err(format!("unknown arguments\n{USAGE}")),
    }
    Ok(())
}

/// Opens the window, and returns when it is closed.
fn show(model: &str) {
    println!("{}", CREDITS.join("\n"));
    Game::new()
        .title("Sponza")
        .window_size(1600, 900)
        .scene_document(scene(model))
        .render_pipeline_config(sponza_viewer::config())
        .plugin(FlyCameraPlugin)
        .plugin(viewer::ViewerPlugin)
        .run();
}

/// The scene, seen from the first camera of the file.
fn scene(model: &str) -> SceneDocument {
    let mut document = SceneDocument::new("Sponza");
    let (mut transform, mut camera) = (Transform::default(), Camera::default());
    CAMERAS[0].apply(&mut transform, &mut camera);
    let _ = document
        .spawn("Camera")
        .position_vec(transform.position)
        .rotation(transform.rotation)
        .camera(camera)
        .component("CameraExposure", &sponza_viewer::camera_exposure())
        .build();
    sponza_viewer::spawn(&mut document, model);
    document
}
