//! GPU uniform structures for TAA.
//!
//! This module contains the uniform buffer structs that are passed to
//! TAA shaders: [`TaaParams`] for algorithm parameters and
//! [`TaaCameraUniform`] for camera matrices with temporal data.

use bytemuck::{Pod, Zeroable};

use super::jitter::apply_jitter_to_projection;
use super::settings::{
    TaaSettings, DEFAULT_CLIP_K, DEFAULT_CLIP_K_HIST, DEFAULT_DEPTH_REJECT_ABS,
    DEFAULT_DEPTH_REJECT_REL, DEFAULT_FEEDBACK_MAX, DEFAULT_FEEDBACK_MIN, DEFAULT_LUMA_DIFF_SCALE,
    DEFAULT_MOTION_SENSITIVITY, DEFAULT_NORMAL_DOT_MIN, DEFAULT_REACTIVE_SCALE,
};

/// TAA uniform parameters for GPU.
///
/// This struct is passed to the shader via a uniform buffer.
/// Contains all parameters needed for AAA-style TAA resolve.
///
/// # Memory Layout
/// - Total size: 64 bytes (4 x vec4)
/// - Alignment: 16 bytes (vec4 alignment)
///
/// Layout in shader:
/// ```wgsl
/// struct TaaParams {
///     inv_size: vec2<f32>,           // 1/width, 1/height
///     size: vec2<f32>,               // width, height
///     feedback_min: f32,
///     feedback_max: f32,
///     motion_sensitivity: f32,
///     reactive_scale: f32,
///     depth_reject_rel: f32,
///     depth_reject_abs: f32,
///     normal_dot_min: f32,
///     luma_diff_scale: f32,
///     exposure_ratio: f32,
///     clip_k: f32,
///     clip_k_hist: f32,
///     _pad: f32,
/// }
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TaaParams {
    // vec4 0: Resolution
    /// Reciprocal of screen resolution (1.0 / width, 1.0 / height).
    pub inv_size: [f32; 2],
    /// Screen resolution (width, height) - for motion vector conversion.
    pub size: [f32; 2],

    // vec4 1: Feedback control
    /// Minimum feedback when confidence is low.
    pub feedback_min: f32,
    /// Maximum feedback when confidence is high.
    pub feedback_max: f32,
    /// Motion sensitivity for feedback reduction.
    pub motion_sensitivity: f32,
    /// Reactive mask scale.
    pub reactive_scale: f32,

    // vec4 2: Disocclusion
    /// Relative depth rejection threshold.
    pub depth_reject_rel: f32,
    /// Absolute depth rejection threshold.
    pub depth_reject_abs: f32,
    /// Minimum normal dot product for acceptance.
    pub normal_dot_min: f32,
    /// Luma difference scale for confidence.
    pub luma_diff_scale: f32,

    // vec4 3: Clipping and HDR
    /// Exposure ratio for history compensation.
    pub exposure_ratio: f32,
    /// Neighborhood variance clip factor.
    pub clip_k: f32,
    /// History moments clip factor.
    pub clip_k_hist: f32,
    /// Padding for 16-byte alignment.
    pub _pad: f32,
}

impl TaaParams {
    /// Creates TAA params from settings and screen dimensions.
    #[must_use]
    pub fn new(settings: &TaaSettings, width: u32, height: u32) -> Self {
        Self {
            inv_size: [1.0 / width as f32, 1.0 / height as f32],
            size: [width as f32, height as f32],
            feedback_min: settings.feedback_min,
            feedback_max: settings.feedback_max,
            motion_sensitivity: settings.motion_sensitivity,
            reactive_scale: settings.reactive_scale,
            depth_reject_rel: settings.depth_reject_rel,
            depth_reject_abs: settings.depth_reject_abs,
            normal_dot_min: settings.normal_dot_min,
            luma_diff_scale: settings.luma_diff_scale,
            exposure_ratio: settings.exposure_ratio,
            clip_k: settings.clip_k,
            clip_k_hist: settings.clip_k_hist,
            _pad: 0.0,
        }
    }
}

impl Default for TaaParams {
    fn default() -> Self {
        Self {
            inv_size: [1.0 / 1920.0, 1.0 / 1080.0],
            size: [1920.0, 1080.0],
            feedback_min: DEFAULT_FEEDBACK_MIN,
            feedback_max: DEFAULT_FEEDBACK_MAX,
            motion_sensitivity: DEFAULT_MOTION_SENSITIVITY,
            reactive_scale: DEFAULT_REACTIVE_SCALE,
            depth_reject_rel: DEFAULT_DEPTH_REJECT_REL,
            depth_reject_abs: DEFAULT_DEPTH_REJECT_ABS,
            normal_dot_min: DEFAULT_NORMAL_DOT_MIN,
            luma_diff_scale: DEFAULT_LUMA_DIFF_SCALE,
            exposure_ratio: 1.0,
            clip_k: DEFAULT_CLIP_K,
            clip_k_hist: DEFAULT_CLIP_K_HIST,
            _pad: 0.0,
        }
    }
}

/// Extended camera uniform for TAA-enabled rendering.
///
/// This struct extends the standard PBR camera uniform with additional fields
/// needed for TAA motion vector generation:
/// - Previous frame's view-projection matrix for temporal reprojection
/// - Current jitter offset for sub-pixel sampling
///
/// # Memory Layout
/// - Total size: 288 bytes (18 x vec4)
/// - Alignment: 16 bytes (mat4x4 alignment)
///
/// # Usage
///
/// Use this instead of `CameraUniformPbr` when TAA is enabled.
/// The previous view-projection matrix should be updated each frame
/// before rendering to enable proper motion vector calculation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TaaCameraUniform {
    /// View matrix (world to camera space).
    pub view: [[f32; 4]; 4],
    /// Projection matrix (camera to clip space) with jitter applied.
    pub projection: [[f32; 4]; 4],
    /// Combined view-projection matrix with jitter.
    pub view_proj: [[f32; 4]; 4],
    /// Previous frame's view-projection matrix (without jitter, for motion vectors).
    pub prev_view_proj: [[f32; 4]; 4],
    /// Camera position in world space (xyz) with padding (w).
    pub camera_position: [f32; 4],
    /// Current jitter offset in pixels (x, y) with padding (z, w).
    pub jitter: [f32; 4],
}

impl TaaCameraUniform {
    /// Creates a new TAA camera uniform with identity matrices.
    #[must_use]
    pub fn new() -> Self {
        Self {
            view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            prev_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 1.0],
            jitter: [0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Creates a TAA camera uniform from matrices, position, and jitter.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix (without jitter)
    /// * `prev_view_proj` - Previous frame's view-projection matrix
    /// * `position` - The camera's world-space position
    /// * `jitter` - The current jitter offset in pixels
    /// * `width` - Screen width in pixels (for jitter conversion)
    /// * `height` - Screen height in pixels (for jitter conversion)
    #[must_use]
    pub fn from_matrices(
        view: glam::Mat4,
        projection: glam::Mat4,
        prev_view_proj: glam::Mat4,
        position: glam::Vec3,
        jitter: [f32; 2],
        width: f32,
        height: f32,
    ) -> Self {
        // Apply jitter to projection matrix
        let mut jittered_proj = projection;
        apply_jitter_to_projection(&mut jittered_proj, jitter, width, height);

        let view_proj = jittered_proj * view;

        Self {
            view: view.to_cols_array_2d(),
            projection: jittered_proj.to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            prev_view_proj: prev_view_proj.to_cols_array_2d(),
            camera_position: [position.x, position.y, position.z, 1.0],
            jitter: [jitter[0], jitter[1], 0.0, 0.0],
        }
    }

    /// Updates the camera uniform for a new frame.
    ///
    /// This method stores the current `view_proj` as `prev_view_proj` before updating.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix (without jitter)
    /// * `position` - The camera's world-space position
    /// * `jitter` - The current jitter offset in pixels
    /// * `width` - Screen width in pixels
    /// * `height` - Screen height in pixels
    pub fn update(
        &mut self,
        view: glam::Mat4,
        projection: glam::Mat4,
        position: glam::Vec3,
        jitter: [f32; 2],
        width: f32,
        height: f32,
    ) {
        // Store current view_proj as previous (the jittered matrix from last frame)
        // This is what was used to render the previous frame
        self.prev_view_proj = self.view_proj;

        // Apply jitter to new projection matrix
        let mut jittered_proj = projection;
        apply_jitter_to_projection(&mut jittered_proj, jitter, width, height);

        let view_proj = jittered_proj * view;

        self.view = view.to_cols_array_2d();
        self.projection = jittered_proj.to_cols_array_2d();
        self.view_proj = view_proj.to_cols_array_2d();
        self.camera_position = [position.x, position.y, position.z, 1.0];
        self.jitter = [jitter[0], jitter[1], 0.0, 0.0];
    }

    /// Updates the camera uniform with explicit previous view-projection.
    ///
    /// Use this when you have direct control over the previous frame's matrix.
    ///
    /// # Arguments
    ///
    /// * `view` - The view matrix
    /// * `projection` - The projection matrix (without jitter)
    /// * `prev_view_proj` - Previous frame's view-projection matrix
    /// * `position` - The camera's world-space position
    /// * `jitter` - The current jitter offset in pixels
    /// * `width` - Screen width in pixels
    /// * `height` - Screen height in pixels
    pub fn update_with_prev(
        &mut self,
        view: glam::Mat4,
        projection: glam::Mat4,
        prev_view_proj: glam::Mat4,
        position: glam::Vec3,
        jitter: [f32; 2],
        width: f32,
        height: f32,
    ) {
        // Apply jitter to projection matrix
        let mut jittered_proj = projection;
        apply_jitter_to_projection(&mut jittered_proj, jitter, width, height);

        let view_proj = jittered_proj * view;

        self.view = view.to_cols_array_2d();
        self.projection = jittered_proj.to_cols_array_2d();
        self.view_proj = view_proj.to_cols_array_2d();
        self.prev_view_proj = prev_view_proj.to_cols_array_2d();
        self.camera_position = [position.x, position.y, position.z, 1.0];
        self.jitter = [jitter[0], jitter[1], 0.0, 0.0];
    }
}

impl Default for TaaCameraUniform {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taa::settings::{
        DEFAULT_CLIP_K, DEFAULT_CLIP_K_HIST, DEFAULT_DEPTH_REJECT_REL, DEFAULT_FEEDBACK_MAX,
        DEFAULT_FEEDBACK_MIN, DEFAULT_MOTION_SENSITIVITY,
    };

    #[test]
    fn test_taa_params_size() {
        // Should be 64 bytes (4 x vec4 worth of data)
        assert_eq!(std::mem::size_of::<TaaParams>(), 64);
    }

    #[test]
    fn test_taa_params_new() {
        let settings = TaaSettings::default();
        let params = TaaParams::new(&settings, 1920, 1080);

        // Check resolution parameters
        assert!((params.inv_size[0] - 1.0 / 1920.0).abs() < 0.00001);
        assert!((params.inv_size[1] - 1.0 / 1080.0).abs() < 0.00001);
        assert!((params.size[0] - 1920.0).abs() < 0.1);
        assert!((params.size[1] - 1080.0).abs() < 0.1);

        // Check AAA parameters are passed correctly
        assert!((params.feedback_min - DEFAULT_FEEDBACK_MIN).abs() < 0.001);
        assert!((params.feedback_max - DEFAULT_FEEDBACK_MAX).abs() < 0.001);
        assert!((params.clip_k - DEFAULT_CLIP_K).abs() < 0.001);
        assert!((params.clip_k_hist - DEFAULT_CLIP_K_HIST).abs() < 0.001);
        assert!((params.motion_sensitivity - DEFAULT_MOTION_SENSITIVITY).abs() < 0.001);
        assert!((params.depth_reject_rel - DEFAULT_DEPTH_REJECT_REL).abs() < 0.0001);
    }

    #[test]
    fn test_taa_camera_uniform_size() {
        // 4 mat4x4 (4 * 64 = 256) + 2 vec4 (2 * 16 = 32) = 288 bytes
        assert_eq!(std::mem::size_of::<TaaCameraUniform>(), 288);
    }

    #[test]
    fn test_taa_camera_uniform_default() {
        let uniform = TaaCameraUniform::default();
        assert_eq!(uniform.view, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.projection, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(uniform.view_proj, glam::Mat4::IDENTITY.to_cols_array_2d());
        assert_eq!(
            uniform.prev_view_proj,
            glam::Mat4::IDENTITY.to_cols_array_2d()
        );
        assert_eq!(uniform.camera_position, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(uniform.jitter, [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_taa_camera_uniform_from_matrices() {
        let view = glam::Mat4::look_at_rh(
            glam::Vec3::new(0.0, 5.0, 10.0),
            glam::Vec3::ZERO,
            glam::Vec3::Y,
        );
        let projection =
            glam::Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let prev_view_proj = projection * view;
        let position = glam::Vec3::new(0.0, 5.0, 10.0);
        let jitter = [0.25, -0.125];

        let uniform = TaaCameraUniform::from_matrices(
            view,
            projection,
            prev_view_proj,
            position,
            jitter,
            1920.0,
            1080.0,
        );

        assert_eq!(uniform.view, view.to_cols_array_2d());
        assert_eq!(uniform.prev_view_proj, prev_view_proj.to_cols_array_2d());
        assert_eq!(uniform.camera_position, [0.0, 5.0, 10.0, 1.0]);
        assert!((uniform.jitter[0] - 0.25).abs() < 0.001);
        assert!((uniform.jitter[1] - -0.125).abs() < 0.001);
    }
}
