//! Runs the demo game: `cargo run -p vibe-demo`, or `cargo run -p vibe-demo -- <project>`
//! for another project folder. A build of the demo runs the project beside its program
//! (ADR-0034). With `--replay <recording>` the game plays a recording of a player from its
//! start, prints its checkpoints and ends with the recording, in its window or, with
//! `--no-window`, without one (REQ-DEMO-018). A replay first names the commit that the program
//! was built from.

use std::process::ExitCode;

use vibe_demo::replay::{
    replay_arguments, replay_passed, replaying_file, run_without_window, REPLAY_USAGE,
};
use vibe_engine::assets::project::Project;

fn main() -> ExitCode {
    env_logger::init();
    let asked = match replay_arguments(std::env::args_os().skip(1)) {
        Ok(asked) => asked,
        Err(error) => {
            eprintln!("vibe-demo: {error}\nusage: {REPLAY_USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let folder = vibe_demo::project_folder(asked.rest.into_iter());
    let project = match Project::open(&folder) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("Cannot open the project {}: {error}", folder.display());
            return ExitCode::FAILURE;
        }
    };
    let game = vibe_demo::game(project);
    let Some(file) = asked.recording else {
        game.run();
        return ExitCode::SUCCESS;
    };
    println!(
        "replay of {} by vibe-demo built from {}",
        file.display(),
        env!("VIBE_DEMO_REVISION")
    );
    let game = match replaying_file(game, &file) {
        Ok(game) => game,
        Err(error) => {
            eprintln!("Cannot read the recording {}: {error}", file.display());
            return ExitCode::FAILURE;
        }
    };
    if asked.no_window {
        run_without_window(game);
    } else {
        game.run();
    }
    if replay_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
