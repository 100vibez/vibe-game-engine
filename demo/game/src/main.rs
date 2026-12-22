//! Runs the demo game: `cargo run -p vibe-demo`, or `cargo run -p vibe-demo -- <project>`
//! for another project folder. A build of the demo runs the project beside its program
//! (ADR-0034). With `--replay <recording>` the game plays a recording of a player from its
//! start, prints its checkpoints and ends with the recording (REQ-DEMO-018).

use std::process::ExitCode;

use vibe_engine::assets::project::Project;

fn main() -> ExitCode {
    env_logger::init();
    let (replay, arguments) = vibe_demo::replay::replay_argument(std::env::args_os().skip(1));
    let folder = vibe_demo::project_folder(arguments.into_iter());
    let project = match Project::open(&folder) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("Cannot open the project {}: {error}", folder.display());
            return ExitCode::FAILURE;
        }
    };
    let game = vibe_demo::game(project);
    let Some(file) = replay else {
        game.run();
        return ExitCode::SUCCESS;
    };
    match vibe_demo::replay::replaying_file(game, &file) {
        Ok(game) => game.run(),
        Err(error) => {
            eprintln!("Cannot read the recording {}: {error}", file.display());
            return ExitCode::FAILURE;
        }
    }
    if vibe_demo::replay::replay_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
