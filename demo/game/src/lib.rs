//! The demo game: a small game made in the editor and run by the engine
//! (`devlog/roadmap/demo-game.md`).
//!
//! The game is the project in `demo/project`, which the editor opens. This crate starts the
//! engine on it: the engine reads the project file and runs its start scene
//! (ADR-0023). The game logic of the demo will be added here.

use std::ffi::OsString;
use std::path::PathBuf;

use vibe_engine::assets::project::Project;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{LampShadows, QualityTier, SunShadows};

/// The project folder of the demo in this repository, where the crate was built.
pub const PROJECT_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../project");

/// The folder of the project to run: the first argument when there is one, or else
/// [`PROJECT_FOLDER`].
pub fn project_folder(mut arguments: impl Iterator<Item = OsString>) -> PathBuf {
    arguments
        .next()
        .map_or_else(|| PathBuf::from(PROJECT_FOLDER), PathBuf::from)
}

/// The game on a project, as the demo runs it.
#[must_use]
pub fn game(project: Project) -> Game {
    // The sun of the scenes casts shadows, so the renderer has to draw them.
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..Default::default()
    };
    Game::new().project(project).render_pipeline_config(config)
}
