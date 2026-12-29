//! The render settings of the open project, which the viewport draws with and the Project
//! Settings change (REQ-EDITOR-095, REQ-EDITOR-096, ADR-0045), and which reach a game that
//! plays in the Viewport (REQ-EDITOR-267).

use std::path::PathBuf;

use vibe_engine::renderer::{LampShadows, QualityTier, RenderChoices, RenderConfig, SunShadows};
use vibe_engine::{read_render_choices, rendering_file, write_render_choices};

use super::{EditorSession, NoticeLevel};

/// Where the render settings of the viewport come from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RenderSource {
    /// No project is open, so there is no game to draw as: the editor's own settings
    /// ([`viewport_config`]).
    #[default]
    NoProject,
    /// The project has no file of render settings: the engine's defaults, as a game that
    /// sets nothing draws.
    Missing,
    /// The file of the project.
    File,
    /// The file cannot be read, for this reason: the engine's defaults.
    Unreadable(String),
}

/// The render settings of the open project.
#[derive(Debug, Default)]
pub(super) struct ProjectRendering {
    choices: RenderChoices,
    source: RenderSource,
}

/// The configuration that the viewport draws with when no project is open: the default one
/// of a game, with the shadows of the sun and of lamps, so that a light that casts shadows
/// casts them in the viewport too (REQ-EDITOR-068, issue #658).
#[must_use]
pub fn viewport_config() -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..RenderConfig::default()
    }
}

impl EditorSession {
    /// The render settings of the open project: those of its file, or the engine's defaults
    /// when it has none or it cannot be read.
    #[must_use]
    pub fn render_choices(&self) -> &RenderChoices {
        &self.rendering.choices
    }

    /// Where the render settings of the viewport come from.
    #[must_use]
    pub fn render_source(&self) -> &RenderSource {
        &self.rendering.source
    }

    /// The file of render settings of the open project, whether it exists or not.
    #[must_use]
    pub fn rendering_file(&self) -> Option<PathBuf> {
        let project = self.project.as_ref()?;
        Some(rendering_file(&project.paths.config_dir))
    }

    /// Makes `choices` the render settings of the open project and writes them to its file.
    /// The viewport draws with them from its next picture, and a game that plays in the
    /// Viewport gets them at once (REQ-EDITOR-267). Returns whether they were written; a
    /// failure is reported as a notice and leaves the settings as they were.
    pub fn set_render_choices(&mut self, choices: RenderChoices) -> bool {
        let Some(file) = self.rendering_file() else {
            return false;
        };
        if let Err(error) = write_render_choices(&file, &choices) {
            self.notify(NoticeLevel::Error, error);
            return false;
        }
        self.send_render_choices(&choices);
        self.rendering = ProjectRendering {
            choices,
            source: RenderSource::File,
        };
        true
    }

    /// Sends the render settings to the game of the Play: to a game in the Viewport; a game
    /// in its own window has no channel, and a notice says that it gets them at the next
    /// Play.
    fn send_render_choices(&mut self, choices: &RenderChoices) {
        if let Some(game) = self.viewport_game.as_mut() {
            game.send_render_choices(choices.clone());
        } else if self.plays_in_window() {
            let message = "The game in its own window draws with the changed render settings \
                           from the next Play";
            self.notify(NoticeLevel::Info, message.to_owned());
        }
    }

    /// Reads the render settings of the open project again, as when it was opened.
    pub fn read_render_choices(&mut self) {
        self.rendering = match self.rendering_file() {
            None => ProjectRendering::default(),
            Some(file) => match read_render_choices(&file) {
                Ok(Some(choices)) => ProjectRendering {
                    choices,
                    source: RenderSource::File,
                },
                Ok(None) => ProjectRendering {
                    choices: RenderChoices::default(),
                    source: RenderSource::Missing,
                },
                Err(reason) => {
                    self.notify(NoticeLevel::Error, reason.clone());
                    ProjectRendering {
                        choices: RenderChoices::default(),
                        source: RenderSource::Unreadable(reason),
                    }
                }
            },
        };
    }

    /// The configuration of the picture of the scene in the viewport: that of
    /// [`Self::viewport_render`] in the view mode of the viewport. While the scene is edited
    /// it also shows what only casts a shadow, so that an author finds it and picks it
    /// (REQ-RND-157). In play the picture is as a game draws it.
    #[must_use]
    pub fn scene_picture_config(&self) -> RenderConfig {
        let mut config = self.view_mode.applied_to(self.viewport_render().0);
        config.debug.shadow_only_shown = self.shows_shadow_only();
        config
    }

    /// Whether the viewport shows what only casts a shadow, and a click meets it: while the
    /// scene is edited, and not in play (REQ-RND-157).
    pub(crate) fn shows_shadow_only(&self) -> bool {
        !self.play_state.is_play_mode()
    }

    /// The configuration that the viewport draws with, and what the viewport says about it
    /// when it is not the one of the project's file.
    #[must_use]
    pub fn viewport_render(&self) -> (RenderConfig, Option<String>) {
        const DEFAULTS: &str = "Drawn with the engine's default render settings";
        let file = || {
            let file = self.rendering_file().unwrap_or_default();
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            name.into_owned()
        };
        match &self.rendering.source {
            RenderSource::NoProject => (viewport_config(), None),
            RenderSource::Missing => {
                let note = format!(
                    "{DEFAULTS}: the project has no {} yet (Edit > Project Settings). \
                     A game may set its own in code",
                    file()
                );
                (RenderConfig::default(), Some(note))
            }
            RenderSource::Unreadable(reason) => (
                RenderConfig::default(),
                Some(format!("{DEFAULTS}: {reason}")),
            ),
            RenderSource::File => {
                let config = self.rendering.choices.config();
                match config.validate() {
                    Ok(()) => (config, None),
                    Err(error) => (
                        RenderConfig::default(),
                        Some(format!("{DEFAULTS}: {error}")),
                    ),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;
    use vibe_engine::renderer::{Quality, Surface};

    use super::*;
    use crate::project::ProjectState;
    use crate::session::PlayState;

    fn session_with_project(dir: &TempDir) -> EditorSession {
        let root = dir.path().join("Game");
        ProjectState::create(&root, "Game").expect("a project");
        let mut session = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
        session.open_project(&root).expect("the project opens");
        session
    }

    // REQ-RND-157, criterion 7
    #[test]
    fn req_rnd_157_what_only_casts_is_shown_while_a_scene_is_edited_and_not_in_play() {
        let dir = TempDir::new().expect("a folder");
        let mut session = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
        let edited = session.scene_picture_config();
        assert!(edited.debug.shadow_only_shown);
        for play in [PlayState::Playing, PlayState::Paused] {
            session.play_state = play;
            let played = session.scene_picture_config();
            assert!(!played.debug.shadow_only_shown, "{play:?}");
            // Nothing else differs.
            let mut shown = played;
            shown.debug.shadow_only_shown = true;
            assert_eq!(shown, edited);
        }
        // Nothing that is not the viewport of an editor has it.
        assert!(!session.viewport_render().0.debug.shadow_only_shown);
        assert!(!RenderConfig::default().debug.shadow_only_shown);
    }

    #[test]
    fn req_editor_095_without_a_project_the_editor_has_its_own_settings() {
        let dir = TempDir::new().expect("a folder");
        let session = EditorSession::with_preferences_path(dir.path().join("prefs.json"));

        assert_eq!(session.render_source(), &RenderSource::NoProject);
        assert_eq!(session.viewport_render(), (viewport_config(), None));
    }

    #[test]
    fn req_editor_096_a_new_project_has_the_settings_of_a_new_project() {
        let dir = TempDir::new().expect("a folder");
        let session = session_with_project(&dir);

        let file = session.rendering_file().expect("a file");
        assert!(
            file.ends_with("Config/Rendering.json"),
            "{}",
            file.display()
        );
        assert!(file.is_file());
        assert_eq!(session.render_source(), &RenderSource::File);
        assert_eq!(session.render_choices(), &RenderChoices::for_new_project());
        let (config, note) = session.viewport_render();
        assert_eq!(config, RenderChoices::for_new_project().config());
        assert_eq!(note, None);
    }

    #[test]
    fn req_editor_095_a_project_without_the_file_is_drawn_with_the_defaults_and_says_so() {
        let dir = TempDir::new().expect("a folder");
        let mut session = session_with_project(&dir);
        let file = session.rendering_file().expect("a file");
        std::fs::remove_file(&file).expect("removed");
        session.read_render_choices();

        assert_eq!(session.render_source(), &RenderSource::Missing);
        let (config, note) = session.viewport_render();
        assert_eq!(config, RenderConfig::default());
        assert!(note.expect("a note").contains("Rendering.json"));

        std::fs::write(&file, r#"{ "bloom": "yes" }"#).expect("written");
        session.read_render_choices();
        assert!(matches!(
            session.render_source(),
            RenderSource::Unreadable(_)
        ));
        let (config, note) = session.viewport_render();
        assert_eq!(config, RenderConfig::default());
        assert!(note.expect("a note").contains("Rendering.json"));
    }

    #[test]
    fn req_editor_096_a_change_is_written_and_drawn() {
        let dir = TempDir::new().expect("a folder");
        let mut session = session_with_project(&dir);
        let choices = RenderChoices {
            ambient_occlusion: Quality::Ultra,
            ..RenderChoices::for_new_project()
        };

        assert!(session.set_render_choices(choices.clone()));

        let file = session.rendering_file().expect("a file");
        let read = read_render_choices(&file).expect("readable");
        assert_eq!(read, Some(choices.clone()));
        assert_eq!(session.viewport_render().0, choices.config());
    }

    #[test]
    fn req_editor_095_a_frame_that_the_renderer_refuses_is_drawn_with_the_defaults() {
        let dir = TempDir::new().expect("a folder");
        let mut session = session_with_project(&dir);
        let choices = RenderChoices {
            surface: Surface::None,
            ..RenderChoices::for_new_project()
        };
        session.set_render_choices(choices);

        let (config, note) = session.viewport_render();
        assert_eq!(config, RenderConfig::default());
        assert!(note.expect("a note").contains("occlusion"));
    }
}
