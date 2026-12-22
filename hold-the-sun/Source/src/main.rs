//! Launch the project beside the executable, from a checkout, or at the supplied path.
use std::{path::PathBuf, process::ExitCode};
use vibe_engine::assets::project::Project;

fn main() -> ExitCode {
    env_logger::init();
    let folder = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()?
                .parent()
                .filter(|p| p.join("HoldTheSun.vproject").is_file())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."));
    match Project::open(&folder) {
        Ok(project) => {
            hold_the_sun::gameplay::game(project).run();
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Cannot open {}: {error}", folder.display());
            ExitCode::FAILURE
        }
    }
}
