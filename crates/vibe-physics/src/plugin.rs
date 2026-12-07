//! Physics plugin for Vibe engine.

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
        app.add_event::<CollisionStarted>()
            .add_event::<CollisionStopped>()
            .add_event::<ContactForceEvent>();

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
        app.add_event::<CollisionStarted>()
            .add_event::<CollisionStopped>()
            .add_event::<ContactForceEvent>();

        log::info!("PhysicsPlugin initialized with custom config");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_core_012_the_events_of_physics_are_added_and_dropped() {
        use std::time::Duration;
        use vibe_core::ecs::Events;
        use vibe_core::Clock;

        for with_config in [false, true] {
            let mut app = App::new();
            if with_config {
                app.add_plugin(PhysicsPluginWithConfig::new(PhysicsConfig::default()));
            } else {
                app.add_plugin(PhysicsPlugin);
            }
            let pair = (app.world_mut().spawn_empty(), app.world_mut().spawn_empty());
            let world = app.world_mut();
            world
                .resource_mut::<Events<CollisionStarted>>()
                .send(CollisionStarted::new(pair.0, pair.1));
            world
                .resource_mut::<Events<CollisionStopped>>()
                .send(CollisionStopped::new(pair.0, pair.1));
            world
                .resource_mut::<Events<ContactForceEvent>>()
                .send(ContactForceEvent::new(pair.0, pair.1, 1.0));

            for _ in 0..3 {
                let step = Duration::from_secs(1) / 60;
                app.world_mut().resource_mut::<Clock>().set_frame(step);
                app.update();
            }

            let world = app.world();
            assert!(world.resource::<Events<CollisionStarted>>().is_empty());
            assert!(world.resource::<Events<CollisionStopped>>().is_empty());
            assert!(world.resource::<Events<ContactForceEvent>>().is_empty());
        }
    }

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
