//! The lens of the camera that the frame is drawn from (REQ-RND-099).

use vibe_core::ecs::{Active, Entity, With, World};
use vibe_core::Transform;
use vibe_renderer::{Camera, LensSettings, Projection};

use super::super::state::ExtractedLens;
use super::{active_camera, world_transform, CameraData};
use crate::camera_lens::CameraLens;

/// The lens of the active camera, with how far the thing is that it is focused on. `None`
/// without one, without perspective, and when the frame is not drawn from that camera, as in
/// the free view of the editor.
pub(super) fn collect_lens(world: &mut World, camera: &CameraData) -> Option<ExtractedLens> {
    camera.followed?;
    let entity = active_camera(world)?;
    let lens = *world.get::<CameraLens>(entity)?;
    let projection = world.get::<Camera>(entity)?.projection;
    if !matches!(projection, Projection::Perspective { .. }) {
        return None;
    }
    let on = lens.focus_on.map(|thing| thing.entity());
    Some(ExtractedLens {
        camera: entity,
        settings: LensSettings {
            focus_distance: lens.focus_distance,
            aperture: lens.aperture,
            largest_blur: lens.largest_blur,
        },
        on,
        distance: on.and_then(|thing| distance_of(world, thing, camera)),
        pull_seconds: lens.pull_seconds,
    })
}

/// How far `thing` is along the view. `None` when it is gone, not active or behind the camera.
fn distance_of(world: &mut World, thing: Entity, camera: &CameraData) -> Option<f32> {
    let mut there = world.query_filtered::<Entity, (With<Transform>, Active)>();
    there.get(world, thing)?;
    let place = world_transform(world, thing).w_axis.truncate();
    let distance = -camera.view.transform_point3(place).z;
    (distance > camera.near).then_some(distance)
}
