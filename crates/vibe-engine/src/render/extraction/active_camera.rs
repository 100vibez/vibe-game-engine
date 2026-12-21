//! Which camera the frame is drawn from (REQ-RND-033).
//!
//! The renderer and the fly camera both ask this module, so that the camera that is
//! moved is the camera that is drawn.

use vibe_core::ecs::{Active, Entity, With, World};
use vibe_core::Transform;
use vibe_renderer::{Camera, CameraExposure};

/// The active cameras of the last warning about several of them.
#[derive(Default)]
struct SeveralActiveCameras {
    warned_for: Vec<Entity>,
}
vibe_core::resource!(SeveralActiveCameras);

impl SeveralActiveCameras {
    /// Returns whether a warning is due for these active cameras: once for each set of
    /// several of them.
    fn needs_warning(&mut self, active: &[Entity]) -> bool {
        if active.len() < 2 || self.warned_for == active {
            return false;
        }
        self.warned_for = active.to_vec();
        true
    }
}

/// Returns the camera that the frame is drawn from: of the active cameras with a
/// transform, the first in the order of [`Entity`]; `None` if no camera is active.
///
/// When several cameras are active, the choice stays the same as long as the set of
/// active cameras does not change, and a warning is written once for that set.
pub(crate) fn active_camera(world: &mut World) -> Option<Entity> {
    let mut query = world.query_filtered::<(Entity, &Camera), (With<Transform>, Active)>();
    let mut active: Vec<Entity> = query
        .iter(world)
        .filter(|(_, camera)| camera.is_active)
        .map(|(entity, _)| entity)
        .collect();
    active.sort_unstable();
    let chosen = active.first().copied()?;
    if active.len() > 1 && warning_due(world, &active) {
        log::warn!(
            "{} cameras are active; the frame is drawn from {chosen:?}, the first of them in the order of entities",
            active.len()
        );
    }
    Some(chosen)
}

/// The factor for the light of the frame: that of the [`CameraExposure`] of the active camera,
/// or 1 when it has none, so that the light is shown as it is (ADR-0040).
pub(crate) fn exposure_of_active_camera(world: &mut World) -> f32 {
    let camera = active_camera(world);
    let exposure = camera.and_then(|entity| world.get::<CameraExposure>(entity).copied());
    exposure.map_or(1.0, CameraExposure::exposure)
}

fn warning_due(world: &mut World, active: &[Entity]) -> bool {
    if !world.contains_resource::<SeveralActiveCameras>() {
        world.insert_resource(SeveralActiveCameras::default());
    }
    world
        .resource_mut::<SeveralActiveCameras>()
        .needs_warning(active)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(world: &mut World, is_active: bool) -> Entity {
        let camera = Camera {
            is_active,
            ..Default::default()
        };
        world.spawn((Transform::default(), camera))
    }

    #[test]
    fn an_inactive_camera_is_never_chosen() {
        let mut world = World::new();
        camera(&mut world, false);
        let active = camera(&mut world, true);
        assert_eq!(active_camera(&mut world), Some(active));
    }

    #[test]
    fn no_camera_is_chosen_when_none_is_active() {
        let mut world = World::new();
        camera(&mut world, false);
        assert_eq!(active_camera(&mut world), None);
    }

    // REQ-RND-033, criterion 4
    #[test]
    fn several_active_cameras_give_a_stable_choice() {
        let mut world = World::new();
        let first = camera(&mut world, true);
        camera(&mut world, true);
        assert_eq!(active_camera(&mut world), Some(first));
        assert_eq!(active_camera(&mut world), Some(first));
    }

    // REQ-RND-033, criterion 4
    #[test]
    fn the_warning_is_due_once_for_each_set_of_active_cameras() {
        let mut world = World::new();
        let a = camera(&mut world, true);
        let b = camera(&mut world, true);
        let c = camera(&mut world, true);
        let mut several = SeveralActiveCameras::default();
        assert!(!several.needs_warning(&[a]));
        assert!(several.needs_warning(&[a, b]));
        assert!(!several.needs_warning(&[a, b]));
        assert!(several.needs_warning(&[a, b, c]));
    }
}
