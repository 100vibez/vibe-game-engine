//! Draw through the editor lens after extracting from the player's viewpoint (ADR-0151).

use super::extraction::{lens_data, CameraData};
use crate::editor_channel::PlayInEditor;
use vibe_core::ecs::World;
use vibe_renderer::Camera;

pub(super) fn apply(world: &World, size: (u32, u32), camera: &mut CameraData) {
    let request = world.get_resource::<PlayInEditor>();
    let Some((place, projection)) = request.and_then(|play| play.camera.editor) else {
        return;
    };
    let lens = Camera {
        projection,
        is_active: true,
    };
    *camera = CameraData {
        art_grid: camera.art_grid,
        followed: camera.followed,
        ..lens_data(place, &lens, size.0 as f32 / size.1 as f32)
    };
}
