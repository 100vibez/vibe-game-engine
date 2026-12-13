//! Runs the demo game: `cargo run -p vibe-demo`, or `cargo run -p vibe-demo -- <project>`
//! for another project folder. A build of the demo runs the project beside its program
//! (ADR-0034).

use std::process::ExitCode;

use vibe_engine::assets::project::Project;

fn main() -> ExitCode {
    env_logger::init();
    let folder = vibe_demo::project_folder(std::env::args_os().skip(1));
    match Project::open(&folder) {
        Ok(project) => {
            vibe_demo::game(project).run();
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Cannot open the project {}: {error}", folder.display());
            ExitCode::FAILURE
        }
    }
}
