//! The warning about an orthographic camera whose height cannot be used.

use vibe_core::ecs::World;
use vibe_renderer::Projection;

/// Whether the camera of the frame before had a height that cannot be used, so that a
/// warning is written once and not in every frame.
#[derive(Default)]
struct UnusableHeight(bool);
vibe_core::resource!(UnusableHeight);

/// Writes a warning when the frame is drawn from a camera whose height cannot be used, and
/// again only after a camera that can be used. Returns whether it wrote one.
pub(super) fn warn_if_unusable(world: &mut World, projection: &Projection) -> bool {
    let unusable = !projection.has_usable_height();
    if !world.contains_resource::<UnusableHeight>() {
        world.insert_resource(UnusableHeight::default());
    }
    let before = std::mem::replace(&mut world.resource_mut::<UnusableHeight>().0, unusable);
    let due = unusable && !before;
    if due {
        log::warn!(
            "The height of an orthographic camera has to be a finite number above 0: \
             {projection:?}. The view is drawn {} world units high",
            Projection::FALLBACK_HEIGHT
        );
    }
    due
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
}
