//! Render pipeline configuration resource.

use bevy_ecs::prelude::Resource;
use vibe_renderer::RenderPipelineConfig;

/// ECS resource wrapper for render pipeline configuration.
#[derive(Resource, Clone)]
pub struct RenderPipelineConfigResource(pub RenderPipelineConfig);

impl Default for RenderPipelineConfigResource {
    fn default() -> Self {
        Self(RenderPipelineConfig::default())
    }
}

impl RenderPipelineConfigResource {
    /// Returns the inner configuration.
    #[must_use]
    pub fn config(&self) -> &RenderPipelineConfig {
        &self.0
    }

    /// Replaces the inner configuration.
    pub fn set(&mut self, config: RenderPipelineConfig) {
        self.0 = config.normalized();
    }
}
