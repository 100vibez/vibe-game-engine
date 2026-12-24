//! Draw through the editor lens after extracting from the player's viewpoint (ADR-0151).

use super::extraction::{lens_data, CameraData, ExtractedSceneData};
use crate::editor_channel::PlayInEditor;
use vibe_core::ecs::World;
use vibe_renderer::Camera;

pub(super) fn apply(world: &World, size: (u32, u32), scene: &mut ExtractedSceneData) {
    let request = world.get_resource::<PlayInEditor>();
    let Some((place, projection)) = request.and_then(|play| play.camera.editor) else {
        return;
    };
    let lens = Camera {
        projection,
        is_active: true,
    };
    scene.hold_exposure = true;
    scene.lens = None;
    let camera = &mut scene.camera;
    *camera = CameraData {
        art_grid: camera.art_grid,
        followed: camera.followed,
        ..lens_data(place, &lens, size.0 as f32 / size.1 as f32)
    };
}
