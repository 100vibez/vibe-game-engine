//! Core plugin that adds essential engine systems.

use crate::systems::propagate_transforms;
use crate::{App, Plugin};

/// Core plugin that adds essential engine systems.
///
/// This plugin automatically adds the core systems required for the engine
/// to function properly, such as:
/// - Transform propagation system (updates `GlobalTransform` from hierarchy)
///
/// # Example
///
/// ```no_run
/// use vibe_core::{App, CorePlugin};
///
/// let mut app = App::new();
/// app.add_plugin(CorePlugin);
/// ```
pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        // Add the transform propagation system
        app.add_system(propagate_transforms);
    }

    fn name(&self) -> &'static str {
        "CorePlugin"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{GlobalTransform, Transform};
    use glam::Vec3;

    #[test]
    fn test_core_plugin_adds_systems() {
        let mut app = App::new();
        app.add_plugin(CorePlugin);

        // Spawn an entity with Transform and GlobalTransform
        let entity = app
            .world_mut()
            .spawn((
                Transform::from_position(Vec3::new(5.0, 10.0, 15.0)),
                GlobalTransform::default(),
            ))
            .id();

        // Run one update cycle
        app.update();

        // Verify that the transform propagation system ran
        let global_transform = app.world().get::<GlobalTransform>(entity).unwrap();
        assert_eq!(global_transform.position(), Vec3::new(5.0, 10.0, 15.0));
    }
}
