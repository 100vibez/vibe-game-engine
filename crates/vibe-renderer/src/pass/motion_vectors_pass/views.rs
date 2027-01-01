//! The cameras that the motion of objects is drawn with.

use bytemuck::{Pod, Zeroable};

use crate::pass::node::PassResources;

/// The cameras of `object_motion.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct ObjectViews {
    /// The lens, the view and the place of the camera that the depth was drawn with.
    projection: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    camera_position: [f32; 4],
    /// The whole matrix of this frame without jitter, and that of the frame before.
    now: [[f32; 4]; 4],
    before: [[f32; 4]; 4],
}

impl ObjectViews {
    pub const SIZE: usize = std::mem::size_of::<Self>();

    pub fn of(resources: &PassResources) -> Self {
        let view = resources.camera_view;
        let now = resources.camera_projection_unjittered * view;
        Self {
            projection: resources.camera_projection.to_cols_array_2d(),
            view: view.to_cols_array_2d(),
            camera_position: resources.camera_position.extend(1.0).to_array(),
            now: now.to_cols_array_2d(),
            before: resources.prev_view_proj.to_cols_array_2d(),
        }
    }
}
