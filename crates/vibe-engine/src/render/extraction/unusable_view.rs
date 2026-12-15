//! The warnings about a camera whose height, or whose near and far planes, cannot be used.

use vibe_core::ecs::World;
use vibe_renderer::Projection;

/// What could not be used of the camera of the frame before, so that a warning is written
/// once and not in every frame.
#[derive(Default)]
struct Unusable {
    height: bool,
    planes: bool,
}
vibe_core::resource!(Unusable);

/// Writes a warning when the frame is drawn from a camera whose height or planes cannot be
/// used, and again only after a camera whose height or planes could be used. Returns whether
/// it wrote one.
pub(super) fn warn_if_unusable(world: &mut World, projection: &Projection) -> bool {
    if !world.contains_resource::<Unusable>() {
        world.insert_resource(Unusable::default());
    }
    let mut before = world.resource_mut::<Unusable>();
    let height = is_new(&mut before.height, !projection.has_usable_height());
    let planes = is_new(&mut before.planes, !projection.has_usable_planes());
    if height {
        log::warn!(
            "The height of an orthographic camera has to be a finite number above 0: \
             {projection:?}. The view is drawn {} world units high",
            Projection::FALLBACK_HEIGHT
        );
    }
    if planes {
        let (near, far) = Projection::FALLBACK_PLANES;
        log::warn!(
            "The near plane of a camera has to be before its far plane, both finite numbers, \
             and with perspective both above 0: {projection:?}. The view is drawn with near \
             {near} and far {far}"
        );
    }
    height || planes
}

/// Keeps whether something is wrong now, and returns whether it was not before.
fn is_new(was: &mut bool, now: bool) -> bool {
    let before = std::mem::replace(was, now);
    now && !before
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_renderer::Camera;

    // REQ-RND-039, criterion 4
    #[test]
    fn req_rnd_039_the_warning_is_written_once_for_each_time_the_height_is_unusable() {
        let mut world = World::new();
        let of = |height: f32| Camera::orthographic(height, 0.1, 100.0).projection;
        let heights = [5.0, 0.0, 0.0, -1.0, f32::NAN, 5.0, -1.0];
        let warned = heights.map(|height| warn_if_unusable(&mut world, &of(height)));
        assert_eq!(warned, [false, true, false, false, false, false, true]);
        assert!(!warn_if_unusable(&mut world, &Projection::default()));
    }

    // REQ-RND-001, criterion 5
    #[test]
    fn req_rnd_001_the_warning_is_written_once_for_each_time_the_planes_are_unusable() {
        let mut world = World::new();
        let of = |far: f32| Camera::perspective(60.0, 1.0, far).projection;
        let planes = [100.0, 1.0, 1.0, 0.5, f32::INFINITY, 100.0, 1.0];
        let warned = planes.map(|far| warn_if_unusable(&mut world, &of(far)));
        assert_eq!(warned, [false, true, false, false, false, false, true]);
    }
}
