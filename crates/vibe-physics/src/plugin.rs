//! Physics plugin for Vibe engine.

use vibe_core::ecs::Events;
use vibe_core::plugin::Plugin;
use vibe_core::App;

use crate::config::PhysicsConfig;
use crate::events::{CollisionStarted, CollisionStopped, ContactForceEvent};
use crate::world::PhysicsWorld;

/// Physics plugin that integrates Rapier physics into the Vibe engine.
///
/// # Features
///
/// - Rigid body dynamics (dynamic, static, kinematic)
/// - Collision detection and response
/// - Scene queries (ray casting, point queries)
/// - Collision events
///
/// # Example
///
/// ```ignore
/// use vibe::prelude::*;
/// use vibe_physics::prelude::*;
///
/// let mut app = App::new();
/// app.add_plugin(PhysicsPlugin);
/// ```
pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        // Insert resources
        app.world_mut().insert_resource(PhysicsConfig::default());
        app.world_mut().insert_resource(PhysicsWorld::new());

        // Register events
        app.world_mut().init_resource::<Events<CollisionStarted>>();
        app.world_mut().init_resource::<Events<CollisionStopped>>();
        app.world_mut().init_resource::<Events<ContactForceEvent>>();

        // Add systems to schedule
        // Note: System ordering will be handled by the engine's schedule
        // For now, we register systems that will be called appropriately

        log::info!("PhysicsPlugin initialized");
    }
}

/// Physics plugin with custom configuration.
pub struct PhysicsPluginWithConfig {
    /// The physics configuration to use.
    pub config: PhysicsConfig,
}

impl PhysicsPluginWithConfig {
    /// Creates a new physics plugin with the given configuration.
    #[must_use]
    pub fn new(config: PhysicsConfig) -> Self {
        Self { config }
    }
}

impl Plugin for PhysicsPluginWithConfig {
    fn build(&self, app: &mut App) {
        // Insert resources with custom config
        app.world_mut().insert_resource(self.config.clone());
        app.world_mut().insert_resource(PhysicsWorld::new());

        // Register events
        app.world_mut().init_resource::<Events<CollisionStarted>>();
        app.world_mut().init_resource::<Events<CollisionStopped>>();
        app.world_mut().init_resource::<Events<ContactForceEvent>>();

        log::info!("PhysicsPlugin initialized with custom config");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_creation() {
        let plugin = PhysicsPlugin;
        let _ = plugin;
    }

    #[cfg(feature = "3d")]
    #[test]
    fn test_plugin_with_config_3d() {
        use glam::Vec3;

        let config = PhysicsConfig::default().with_gravity(Vec3::new(0.0, -20.0, 0.0));

        let plugin = PhysicsPluginWithConfig::new(config.clone());
        assert_eq!(plugin.config.gravity, Vec3::new(0.0, -20.0, 0.0));
    }

    #[cfg(all(feature = "2d", not(feature = "3d")))]
    #[test]
    fn test_plugin_with_config_2d() {
        use glam::Vec2;

        let config = PhysicsConfig::default().with_gravity(Vec2::new(0.0, -20.0));

        let plugin = PhysicsPluginWithConfig::new(config.clone());
        assert_eq!(plugin.config.gravity, Vec2::new(0.0, -20.0));
    }
}
