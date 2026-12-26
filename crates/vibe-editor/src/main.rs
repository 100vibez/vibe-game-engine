//! Vibe Editor - Visual scene editor for Vibe Game Engine.

use std::path::Path;

use vibe_editor::asset_names::{convert_project, repair_project};
use vibe_editor::window::{run, RunOptions};

/// The option that converts a project without a window: `vibe-editor
/// --name-assets-by-identity <folder of the project>`.
const CONVERT: &str = "--name-assets-by-identity";

/// The option that does the same for a project whose `.vmeta` files were lost: it finds the
/// assets by their old paths.
const REPAIR: &str = "--name-assets-by-old-path";

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp(None)
        .init();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Some(option @ (CONVERT | REPAIR)) = arguments.first().map(String::as_str) {
        std::process::exit(convert(option, &arguments[1..]));
    }
    log::info!("Starting Vibe Editor");

    if let Err(e) = run(RunOptions::default()) {
        log::error!("Editor error: {e}");
        std::process::exit(1);
    }
}

/// Names the assets in the scenes of a project by identity, prints what changed and what could
/// not be, and gives the exit code: 0 when every name has an identity, 1 when some have not, and
/// 2 when nothing was converted.
fn convert(option: &str, arguments: &[String]) -> i32 {
    let [project] = arguments else {
        eprintln!("Usage: vibe-editor {option} <folder of the project>");
        return 2;
    };
    let project_folder = Path::new(project);
    let converted = if option == REPAIR {
        repair_project(project_folder)
    } else {
        convert_project(project_folder)
    };
    match converted {
        Ok(converted) => {
            println!("{converted}");
            i32::from(!converted.is_complete())
        }
        Err(error) => {
            eprintln!("{project}: {error}");
            2
        }
    }
}
