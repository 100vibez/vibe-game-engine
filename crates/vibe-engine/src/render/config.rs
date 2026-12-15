//! Render pipeline configuration resource.

use vibe_renderer::{RenderChoices, RenderConfig};

/// ECS resource wrapper for render pipeline configuration.
#[derive(Clone)]
pub struct RenderConfigResource(pub RenderConfig);
vibe_core::resource!(RenderConfigResource);

impl Default for RenderConfigResource {
    fn default() -> Self {
        Self(RenderConfig::default())
    }
}

impl RenderConfigResource {
    /// Returns the inner configuration.
    #[must_use]
    pub fn config(&self) -> &RenderConfig {
        &self.0
    }

    /// Replaces the inner configuration.
    pub fn set(&mut self, config: RenderConfig) {
        self.0 = config;
    }

    /// Puts the render settings of a project into the slots of the configuration, and keeps
    /// the game's features, the output and the debug settings
    /// ([`RenderChoices::apply_to`]), as a game does with the project's file when it starts.
    ///
    /// # Errors
    ///
    /// When the renderer refuses the configuration that the choices give
    /// ([`RenderConfig::validate`]); the configuration is then as it was. The text says why.
    pub fn apply_choices(&mut self, choices: &RenderChoices) -> Result<(), String> {
        let mut config = self.0.clone();
        choices.apply_to(&mut config);
        config.validate().map_err(|error| error.to_string())?;
        self.0 = config;
        Ok(())
    }
}
