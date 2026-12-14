//! The render settings of a project, in its folder of configuration (REQ-RND-052, ADR-0045).

use std::path::{Path, PathBuf};

use vibe_assets::project::Project;
use vibe_renderer::{RenderChoices, RenderConfig};

use super::Game;

/// The name of the file of render settings in the folder of configuration of a project
/// (`Config` by default). It holds [`RenderChoices`] as JSON.
pub const RENDERING_FILE: &str = "Rendering.json";

/// The file of render settings of a project whose folder of configuration is `config_dir`.
#[must_use]
pub fn rendering_file(config_dir: &Path) -> PathBuf {
    config_dir.join(RENDERING_FILE)
}

/// Reads the render settings in `file`. `Ok(None)` when there is no such file.
///
/// # Errors
///
/// When the file cannot be read, or holds no [`RenderChoices`]: a field or a word that is not
/// known, or a value of the wrong kind. The message names the file.
pub fn read_render_choices(file: &Path) -> Result<Option<RenderChoices>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{} cannot be read: {error}", file.display())),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("{} has no render settings: {error}", file.display()))
}

/// Writes `choices` into `file`, as JSON that a person can read, with every field. The folder
/// is made when it is not there.
///
/// # Errors
///
/// When the folder or the file cannot be written. The message names the file.
pub fn write_render_choices(file: &Path, choices: &RenderChoices) -> Result<(), String> {
    let cannot =
        |error: &dyn std::fmt::Display| format!("{} cannot be written: {error}", file.display());
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|error| cannot(&error))?;
    }
    let mut text = serde_json::to_string_pretty(choices).map_err(|error| cannot(&error))?;
    text.push('\n');
    std::fs::write(file, text).map_err(|error| cannot(&error))
}

impl Game {
    /// Reads the render settings of `project`, which [`Game::project`] gives to the game. A
    /// file that cannot be read is written to the log, and the game draws with the
    /// configuration of its code.
    pub(super) fn read_rendering(&mut self, project: &Project) {
        let file = rendering_file(&project.paths().config_dir);
        match read_render_choices(&file) {
            Ok(Some(choices)) => {
                log::info!("Drawing with the render settings of {}", file.display());
                self.render_choices = Some(choices);
            }
            Ok(None) => self.render_choices = None,
            Err(error) => {
                log::error!("{error}. The game draws with the render settings of its code");
                self.render_choices = None;
            }
        }
    }

    /// The configuration that the game draws with: that of
    /// [`Game::render_pipeline_config`], or the default, with the render settings of the
    /// project over it.
    pub(super) fn take_render_config(&mut self) -> RenderConfig {
        let mut config = self.pipeline_config.take().unwrap_or_default();
        if let Some(choices) = self.render_choices.take() {
            choices.apply_to(&mut config);
        }
        config
    }
}
