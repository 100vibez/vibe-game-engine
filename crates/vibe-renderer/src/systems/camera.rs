use crate::Camera;
use vibe_core::ecs::{Query, With};
use vibe_core::GlobalTransform;

/// System to compute view-projection matrix from camera transform
pub fn camera_update_system(
    query: Query<(&Camera, &GlobalTransform), With<Camera>>,
    // This will update the camera uniform buffer later
) {
    for (camera, transform) in query.iter() {
        if !camera.is_active {
            continue;
        }

        // Compute view matrix from transform (inverse of camera's world transform)
        let view = transform.matrix().inverse();
        let projection = camera.projection_matrix();
        let _view_proj = projection * view;

        // Log for debugging
        log::trace!("Camera view_proj computed");
    }
}
