//! Physics plugin for Vibe engine.

use vibe_core::ecs::{OrderedSystems, SystemOrder};
use vibe_core::plugin::Plugin;
use vibe_core::{App, Phase, PhysicsSystems, StepPoses};

use crate::changes::{sync_changed_transforms, sync_changed_velocities};
use crate::config::PhysicsConfig;
use crate::events::{CollisionStarted, CollisionStopped, ContactImpact};
use crate::modifiers::{sync_body_modifiers, sync_collision_groups};
use crate::step::physics_step;
use crate::step_poses::{keep_poses_before_step, record_step_poses};
use crate::sync::{sync_new_bodies, sync_new_colliders, sync_removed_bodies};
use crate::systems::{apply_forces, sync_transforms_to_ecs, sync_velocities_from_rapier};
use crate::world::PhysicsWorld;

/// Physics plugin that integrates Rapier physics into the Vibe engine.
///
/// Before Input it removes suspended entities and restores returning ones so queries
/// reflect the active branches even in a frame without a step.
///
/// It adds the systems of physics to the phase `FixedStep`, in this order: remove what
/// lost its components, make new bodies and colliders, give them what their other components
/// ask for, apply forces, step, write the results to the components. It also keeps the poses before and after the step in
/// [`StepPoses`], which the renderer draws a mix of. So the simulation advances by the fixed step of the engine
/// (`vibe_core::FixedTime`), whatever the rate of the display.
///
/// The systems are in the group of their crate, [`PhysicsSystems`]: in an app with the
/// plugins of `vibe-physics` and `vibe-physics-2d`, those of 2D run after those of 3D.
///
/// A `PhysicsConfig` or a `PhysicsWorld` that the app has already is kept.
///
/// # Example
///
/// ```
/// use vibe_core::App;
/// use vibe_physics::prelude::*;
///
/// let mut app = App::new();
/// app.add_plugin(PhysicsPlugin);
/// ```
pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<PhysicsConfig>() {
            app.world_mut().insert_resource(PhysicsConfig::default());
        }
        add_physics(app);
    }
}

/// Physics plugin with custom configuration.
///
/// Its configuration wins over the default of [`PhysicsPlugin`], whichever of the two is
/// added first. Of two configurations given this way, the last wins.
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
        app.world_mut().insert_resource(self.config.clone());
        add_physics(app);
    }
}

/// Says that the systems of physics are in the app, so that a second plugin does not add
/// them again.
struct SystemsAdded;
vibe_core::resource!(SystemsAdded);

/// Adds what both plugins share, once in an app.
fn add_physics(app: &mut App) {
    if !app.world().contains_resource::<PhysicsWorld>() {
        app.world_mut().insert_resource(PhysicsWorld::new());
    }
    if app.world().contains_resource::<SystemsAdded>() {
        return;
    }
    app.world_mut().insert_resource(SystemsAdded);
    app.world_mut().init_resource::<StepPoses>();
    app.before_input(crate::activation::sync_activation);
    app.add_event::<CollisionStarted>()
        .add_event::<CollisionStopped>()
        .add_event::<ContactImpact>();
    let systems = (
        sync_removed_bodies,
        sync_new_bodies,
        sync_new_colliders,
        sync_body_modifiers,
        sync_collision_groups,
        #[cfg(dim3)]
        crate::mass::sync_body_mass,
        #[cfg(dim2)]
        crate::one_way::sync_one_way,
        sync_changed_transforms,
        sync_changed_velocities,
        apply_forces,
        crate::character::move_characters,
        #[cfg(dim3)]
        crate::vehicle::drive_vehicles,
        keep_poses_before_step,
        physics_step,
        sync_transforms_to_ecs,
        record_step_poses,
        sync_velocities_from_rapier,
    );
    app.add_system_in(Phase::FixedStep, in_group(systems.chain()));
    log::info!("PhysicsPlugin initialized");
}

/// Puts the systems of physics in the group of their dimension. Those of 2D run after those
/// of 3D: both write `Transform` and `StepPoses` (ADR-0105).
#[cfg(dim3)]
fn in_group(systems: OrderedSystems) -> OrderedSystems {
    systems.in_group(PhysicsSystems::Dim3)
}

/// Puts the systems of physics in the group of their dimension. Those of 2D run after those
/// of 3D: both write `Transform` and `StepPoses` (ADR-0105).
#[cfg(dim2)]
fn in_group(systems: OrderedSystems) -> OrderedSystems {
    systems
        .in_group(PhysicsSystems::Dim2)
        .after(PhysicsSystems::Dim3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_core_012_the_events_of_physics_are_added_and_dropped() {
        use std::time::Duration;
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
            world.send_event(CollisionStarted::new(pair.0, pair.1));
            world.send_event(CollisionStopped::new(pair.0, pair.1));

            for _ in 0..3 {
                let step = Duration::from_secs(1) / 60;
                app.world_mut().resource_mut::<Clock>().set_frame(step);
                app.update();
            }

            let world = app.world();
            assert_eq!(world.event_count::<CollisionStarted>(), 0);
            assert_eq!(world.event_count::<CollisionStopped>(), 0);
        }
    }

    #[test]
    fn test_plugin_creation() {
        let plugin = PhysicsPlugin;
        let _ = plugin;
    }

    #[cfg(dim3)]
    #[test]
    fn test_plugin_with_config_3d() {
        use glam::Vec3;

        let config = PhysicsConfig::default().with_gravity(Vec3::new(0.0, -20.0, 0.0));

        let plugin = PhysicsPluginWithConfig::new(config.clone());
        assert_eq!(plugin.config.gravity, Vec3::new(0.0, -20.0, 0.0));
    }

    #[cfg(dim2)]
    #[test]
    fn test_plugin_with_config_2d() {
        use glam::Vec2;

        let config = PhysicsConfig::default().with_gravity(Vec2::new(0.0, -20.0));

        let plugin = PhysicsPluginWithConfig::new(config.clone());
        assert_eq!(plugin.config.gravity, Vec2::new(0.0, -20.0));
    }
}
