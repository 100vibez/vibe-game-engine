//! Render pipeline configuration resource.

use vibe_renderer::RenderConfig;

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
}
