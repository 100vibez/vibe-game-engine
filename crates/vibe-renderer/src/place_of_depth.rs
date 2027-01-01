//! From a place of the picture back to the world, counted from the camera (REQ-RND-179).
//!
//! `shaders/place_of_depth.wgsl` does the same for shaders that have the matrices of the camera.

use glam::{Mat4, Vec4};

/// The matrix from a place of the picture, with its depth, to the way from the camera to it along
/// the axes of the world. The place of the camera is in no number of it, so that it is as exact far
/// from the origin of the world as near it.
pub(crate) fn way_from_picture(view: Mat4, projection: Mat4) -> Mat4 {
    let turn = Mat4::from_cols(view.x_axis, view.y_axis, view.z_axis, Vec4::W);
    (projection * turn).inverse()
}

#[cfg(test)]
mod tests;
