//! Temporal Anti-Aliasing (TAA) implementation for Vibe.
//!
//! This module provides a high-quality temporal anti-aliasing solution that uses
//! multiple frames to reduce aliasing artifacts. TAA works by accumulating samples
//! over time with sub-pixel jittering of the camera projection.
//!
//! # Algorithm Overview
//!
//! 1. **Jittering**: Apply sub-pixel offset to the projection matrix using Halton sequence
//! 2. **Motion Vectors**: Calculate per-pixel screen-space motion from velocity buffer
//! 3. **History Reprojection**: Sample previous frame at motion-adjusted coordinates
//! 4. **Neighborhood Clamping**: Clamp history to current frame's local color neighborhood
//! 5. **Temporal Blending**: Blend current frame with clamped history
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::{TaaPipeline, TaaSettings};
//!
//! // Create TAA pipeline with default settings
//! let settings = TaaSettings::default();
//! let taa = TaaPipeline::new(&device, &queue, width, height, &settings);
//!
//! // Each frame:
//! // 1. Apply jitter to camera projection
//! let jitter = taa.get_jitter_offset(frame_count);
//! apply_jitter_to_projection(&mut proj, jitter, width, height);
//!
//! // 2. Render scene with motion vectors
//! // 3. Apply TAA resolve (depth and normal are optional for AAA-style disocclusion)
//! taa.render(&device, &mut encoder, &queue, &current_frame, None, None, Some(&motion_vectors));
//! ```
//!
//! # Pipeline Flow
//!
//! TAA operates in HDR space before tonemapping:
//! ```text
//! HDR Scene -> TAA Resolve -> Bloom -> Tonemapping -> FXAA -> Output
//! ```
//!
//! # References
//!
//! - [High Quality Temporal Supersampling (Unreal Engine)](https://de45xmedrsdbp.cloudfront.net/Resources/files/TemporalAA_small-59732822.pdf)
//! - [A Survey of Temporal Antialiasing Techniques](https://www.elopezr.com/temporal-aa-and-the-quest-for-the-holy-trail/)

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use serde::{Deserialize, Serialize};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, Device, Queue, Sampler, Texture, TextureView,
};

use crate::{hdr_target::HDR_TEXTURE_FORMAT, shader};

/// Embedded TAA shader source.
pub const TAA_SHADER: &str = include_str!("shaders/taa.wgsl");

/// Default number of jitter samples (Halton sequence length).
pub const DEFAULT_JITTER_SAMPLES: u32 = 8;

// =============================================================================
// AAA-Style TAA Default Parameters
// Based on production implementations (UE, RE Engine, id Tech)
// =============================================================================

/// Minimum feedback (history weight) when confidence is low.
/// Lower value = more responsive to changes, less ghosting.
pub const DEFAULT_FEEDBACK_MIN: f32 = 0.05;

/// Maximum feedback (history weight) when confidence is high.
/// Higher value = more temporal stability, slower convergence.
pub const DEFAULT_FEEDBACK_MAX: f32 = 0.95;

/// Motion sensitivity - controls how fast feedback drops with velocity.
/// Higher = reject history faster on motion (less smearing).
pub const DEFAULT_MOTION_SENSITIVITY: f32 = 0.10;

/// Reactive mask scale - multiplier for reactive mask values.
/// Higher = stronger response to reactive areas (particles, transparents).
pub const DEFAULT_REACTIVE_SCALE: f32 = 1.0;

/// Relative depth rejection threshold.
/// Pixels with depth difference > (`curr_depth` * this) are disoccluded.
pub const DEFAULT_DEPTH_REJECT_REL: f32 = 0.01;

/// Absolute depth rejection threshold (world units or linear depth).
/// Ensures small depths still have reasonable threshold.
pub const DEFAULT_DEPTH_REJECT_ABS: f32 = 0.001;

/// Minimum normal dot product for history acceptance.
/// Below this = surface changed = reduce history trust.
pub const DEFAULT_NORMAL_DOT_MIN: f32 = 0.80;

/// Luma difference scale for confidence.
/// Higher = more sensitive to brightness changes (reduces highlight trails).
pub const DEFAULT_LUMA_DIFF_SCALE: f32 = 2.0;

/// Neighborhood variance clip factor (gamma).
/// Higher = more permissive = more history preserved = potentially more ghosting.
pub const DEFAULT_CLIP_K: f32 = 1.25;

/// History moments clip factor.
/// Higher = more permissive temporal variance bounds.
pub const DEFAULT_CLIP_K_HIST: f32 = 1.75;

// Legacy constants for backward compatibility
/// Default feedback factor (legacy - use `feedback_min/max` instead).
pub const DEFAULT_FEEDBACK_FACTOR: f32 = 0.9;

/// Default variance gamma (legacy - use `clip_k` instead).
pub const DEFAULT_VARIANCE_GAMMA: f32 = 1.25;

/// TAA configuration settings.
///
/// These settings control the behavior of the temporal anti-aliasing algorithm.
/// Based on AAA-grade implementations (Unreal Engine, RE Engine, id Tech).
///
/// # Algorithm Overview
///
/// TAA works by accumulating samples over multiple frames with sub-pixel jittering.
/// The key to quality is balancing temporal stability (via history accumulation)
/// against ghosting (via disocclusion detection and adaptive feedback).
///
/// # Default Values
///
/// Default settings are tuned for a balance of quality and responsiveness:
/// - `feedback_min/max`: 0.05 / 0.95 (adaptive blending range)
/// - `motion_sensitivity`: 0.10 (moderate motion rejection)
/// - `clip_k`: 1.25 (variance clipping permissiveness)
///
/// # Quality Presets
///
/// - `TaaSettings::default()` - Balanced quality/performance
/// - `TaaSettings::quality()` - Maximum quality, higher feedback
/// - `TaaSettings::performance()` - Faster convergence, lower feedback
///
/// # Customization Tips
///
/// - **Ghosting**: Lower `feedback_max`, increase `motion_sensitivity`, lower `clip_k`
/// - **Flickering**: Increase `feedback_min`, increase `clip_k`
/// - **Edge trails**: Lower `depth_reject_rel`, lower `normal_dot_min`
/// - **Highlight smearing**: Increase `luma_diff_scale`
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaaSettings {
    /// Whether TAA is enabled.
    pub enabled: bool,

    /// Number of jitter samples in the Halton sequence.
    /// Common values: 8, 16, 32. More samples = better coverage but slower convergence.
    pub jitter_samples: u32,

    // =========================================================================
    // Adaptive Feedback Control
    // =========================================================================
    /// Minimum feedback (history weight) when confidence is low.
    /// Range: 0.0-1.0. Lower = more responsive, less ghosting on changes.
    pub feedback_min: f32,

    /// Maximum feedback (history weight) when confidence is high.
    /// Range: 0.0-1.0. Higher = more stable, slower convergence.
    pub feedback_max: f32,

    /// Motion sensitivity - how fast feedback drops with velocity.
    /// Range: 0.0-1.0. Higher = reject history faster on motion (less smearing).
    pub motion_sensitivity: f32,

    /// Reactive mask scale - multiplier for reactive mask values.
    /// Range: 0.0-2.0. Higher = stronger response to particles/transparents.
    pub reactive_scale: f32,

    // =========================================================================
    // Disocclusion Detection
    // =========================================================================
    /// Relative depth rejection threshold.
    /// Pixels with depth difference > (`curr_depth` * this) are considered disoccluded.
    /// Range: 0.001-0.1. Lower = more aggressive rejection.
    pub depth_reject_rel: f32,

    /// Absolute depth rejection threshold.
    /// Ensures small depths still have reasonable threshold.
    /// Range: 0.0001-0.01. Lower = more aggressive rejection.
    pub depth_reject_abs: f32,

    /// Minimum normal dot product for history acceptance.
    /// Below this threshold, surface is considered changed.
    /// Range: 0.5-0.95. Higher = more aggressive rejection.
    pub normal_dot_min: f32,

    // =========================================================================
    // Variance Clipping
    // =========================================================================
    /// Neighborhood variance clip factor (gamma).
    /// Controls how permissive the AABB clipping is.
    /// Range: 0.5-2.0. Higher = more history preserved, potentially more ghosting.
    pub clip_k: f32,

    /// History moments clip factor.
    /// Controls temporal variance bounds from E[Y], E[Y²].
    /// Range: 1.0-3.0. Higher = more permissive temporal bounds.
    pub clip_k_hist: f32,

    /// Luma difference scale for confidence calculation.
    /// Higher = more sensitive to brightness changes (reduces highlight trails).
    /// Range: 0.5-5.0.
    pub luma_diff_scale: f32,

    // =========================================================================
    // HDR / Exposure
    // =========================================================================
    /// Exposure ratio for history compensation (`prev_exposure` / `curr_exposure`).
    /// Set to 1.0 if not using pre-exposure pipeline.
    pub exposure_ratio: f32,
}

impl Default for TaaSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            jitter_samples: DEFAULT_JITTER_SAMPLES,
            // Adaptive feedback
            feedback_min: DEFAULT_FEEDBACK_MIN,
            feedback_max: DEFAULT_FEEDBACK_MAX,
            motion_sensitivity: DEFAULT_MOTION_SENSITIVITY,
            reactive_scale: DEFAULT_REACTIVE_SCALE,
            // Disocclusion
            depth_reject_rel: DEFAULT_DEPTH_REJECT_REL,
            depth_reject_abs: DEFAULT_DEPTH_REJECT_ABS,
            normal_dot_min: DEFAULT_NORMAL_DOT_MIN,
            // Variance clipping
            clip_k: DEFAULT_CLIP_K,
            clip_k_hist: DEFAULT_CLIP_K_HIST,
            luma_diff_scale: DEFAULT_LUMA_DIFF_SCALE,
            // HDR
            exposure_ratio: 1.0,
        }
    }
}

impl TaaSettings {
    /// Creates TAA settings with the effect disabled.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Creates TAA settings optimized for maximum quality.
    ///
    /// - Higher feedback range for more temporal stability
    /// - More permissive variance clipping
    /// - Lower motion sensitivity (allows more history)
    /// - Best for static or slow-moving scenes
    #[must_use]
    pub fn quality() -> Self {
        Self {
            enabled: true,
            jitter_samples: 16,
            feedback_min: 0.03,
            feedback_max: 0.97,
            motion_sensitivity: 0.05,
            reactive_scale: 1.0,
            depth_reject_rel: 0.01,
            depth_reject_abs: 0.001,
            normal_dot_min: 0.85,
            clip_k: 1.5,
            clip_k_hist: 2.0,
            luma_diff_scale: 1.5,
            exposure_ratio: 1.0,
        }
    }

    /// Creates TAA settings optimized for performance and responsiveness.
    ///
    /// - Lower feedback for faster convergence
    /// - Tighter variance clipping (less ghosting)
    /// - Higher motion sensitivity
    /// - Best for fast-paced games
    #[must_use]
    pub fn performance() -> Self {
        Self {
            enabled: true,
            jitter_samples: 4,
            feedback_min: 0.10,
            feedback_max: 0.85,
            motion_sensitivity: 0.20,
            reactive_scale: 1.5,
            depth_reject_rel: 0.02,
            depth_reject_abs: 0.002,
            normal_dot_min: 0.70,
            clip_k: 1.0,
            clip_k_hist: 1.5,
            luma_diff_scale: 3.0,
            exposure_ratio: 1.0,
        }
    }

    /// Creates TAA settings tuned for minimal ghosting.
    ///
    /// Aggressive rejection settings to minimize ghosting artifacts
    /// at the cost of some temporal stability.
    #[must_use]
    pub fn anti_ghosting() -> Self {
        Self {
            enabled: true,
            jitter_samples: 8,
            feedback_min: 0.10,
            feedback_max: 0.80,
            motion_sensitivity: 0.25,
            reactive_scale: 2.0,
            depth_reject_rel: 0.005,
            depth_reject_abs: 0.0005,
            normal_dot_min: 0.90,
            clip_k: 0.75,
            clip_k_hist: 1.25,
            luma_diff_scale: 4.0,
            exposure_ratio: 1.0,
        }
    }

    // =========================================================================
    // Builder Methods
    // =========================================================================

    /// Sets whether TAA is enabled.
    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the number of jitter samples.
    #[must_use]
    pub fn with_jitter_samples(mut self, samples: u32) -> Self {
        self.jitter_samples = samples.max(1);
        self
    }

    /// Sets the feedback range (min, max).
    #[must_use]
    pub fn with_feedback(mut self, min: f32, max: f32) -> Self {
        self.feedback_min = min.clamp(0.0, 1.0);
        self.feedback_max = max.clamp(self.feedback_min, 1.0);
        self
    }

    /// Sets the motion sensitivity.
    #[must_use]
    pub fn with_motion_sensitivity(mut self, sensitivity: f32) -> Self {
        self.motion_sensitivity = sensitivity.clamp(0.0, 1.0);
        self
    }

    /// Sets the reactive mask scale.
    #[must_use]
    pub fn with_reactive_scale(mut self, scale: f32) -> Self {
        self.reactive_scale = scale.clamp(0.0, 5.0);
        self
    }

    /// Sets depth rejection thresholds.
    #[must_use]
    pub fn with_depth_reject(mut self, relative: f32, absolute: f32) -> Self {
        self.depth_reject_rel = relative.clamp(0.0, 1.0);
        self.depth_reject_abs = absolute.clamp(0.0, 1.0);
        self
    }

    /// Sets the normal dot threshold.
    #[must_use]
    pub fn with_normal_threshold(mut self, dot_min: f32) -> Self {
        self.normal_dot_min = dot_min.clamp(0.0, 1.0);
        self
    }

    /// Sets variance clipping parameters.
    #[must_use]
    pub fn with_clipping(mut self, clip_k: f32, clip_k_hist: f32) -> Self {
        self.clip_k = clip_k.clamp(0.5, 3.0);
        self.clip_k_hist = clip_k_hist.clamp(0.5, 5.0);
        self
    }

    /// Sets the luma difference scale.
    #[must_use]
    pub fn with_luma_diff_scale(mut self, scale: f32) -> Self {
        self.luma_diff_scale = scale.clamp(0.0, 10.0);
        self
    }

    /// Sets the exposure ratio for history compensation.
    #[must_use]
    pub fn with_exposure_ratio(mut self, ratio: f32) -> Self {
        self.exposure_ratio = ratio.max(0.001);
        self
    }

    // =========================================================================
    // Legacy API (Backward Compatibility)
    // =========================================================================

    /// Sets the feedback factor (legacy API).
    ///
    /// This sets both `feedback_min` and `feedback_max` for backward compatibility.
    /// Prefer using `with_feedback(min, max)` for the full AAA behavior.
    #[must_use]
    #[deprecated(since = "0.2.0", note = "Use with_feedback(min, max) instead")]
    pub fn with_feedback_factor(mut self, factor: f32) -> Self {
        let factor = factor.clamp(0.0, 1.0);
        // Map single factor to adaptive range
        self.feedback_min = (factor - 0.1).max(0.0);
        self.feedback_max = factor;
        self
    }

    /// Sets the variance gamma (legacy API).
    ///
    /// This sets `clip_k` for backward compatibility.
    /// Prefer using `with_clipping(clip_k, clip_k_hist)` for the full AAA behavior.
    #[must_use]
    #[deprecated(
        since = "0.2.0",
        note = "Use with_clipping(clip_k, clip_k_hist) instead"
    )]
    pub fn with_variance_gamma(mut self, gamma: f32) -> Self {
        self.clip_k = gamma.clamp(0.5, 3.0);
        self
    }

    /// Returns the effective feedback factor (legacy compatibility).
    ///
    /// Returns `feedback_max` for compatibility with code expecting a single value.
    #[must_use]
    pub fn feedback_factor(&self) -> f32 {
        self.feedback_max
    }

    /// Returns the effective variance gamma (legacy compatibility).
    ///
    /// Returns `clip_k` for compatibility with code expecting a single value.
    #[must_use]
    pub fn variance_gamma(&self) -> f32 {
        self.clip_k
    }
}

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

/// Generates a Halton sequence value for low-discrepancy sampling.
///
/// The Halton sequence provides well-distributed samples that minimize
/// clustering, making it ideal for temporal jittering.
///
/// # Arguments
///
/// * `index` - The sample index (1-based)
/// * `base` - The prime number base (2 and 3 are commonly used)
///
/// # Returns
///
/// A value in the range [0, 1).
#[inline]
#[must_use]
pub fn halton(index: u32, base: u32) -> f32 {
    let mut f = 1.0;
    let mut r = 0.0;
    let mut i = index;
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

/// Generates a 2D jitter offset using Halton(2,3) sequence.
///
/// Returns an offset in the range [-0.5, 0.5] for each axis.
///
/// # Arguments
///
/// * `frame` - The current frame number
/// * `num_samples` - Total number of samples in the sequence
///
/// # Returns
///
/// A 2D jitter offset in pixels.
#[inline]
#[must_use]
pub fn get_jitter_offset(frame: u32, num_samples: u32) -> [f32; 2] {
    let idx = (frame % num_samples) + 1; // Halton is 1-indexed
    [halton(idx, 2) - 0.5, halton(idx, 3) - 0.5]
}

/// Applies jitter offset to a projection matrix.
///
/// This modifies the projection matrix to offset the rendered image by a
/// sub-pixel amount, enabling temporal supersampling.
///
/// # Arguments
///
/// * `proj` - The projection matrix to modify (modified in place)
/// * `jitter` - The jitter offset in pixels
/// * `width` - Screen width in pixels
/// * `height` - Screen height in pixels
///
/// # Example
///
/// ```ignore
/// let jitter = get_jitter_offset(frame, 8);
/// let mut proj = camera.projection_matrix();
/// apply_jitter_to_projection(&mut proj, jitter, width as f32, height as f32);
/// ```
pub fn apply_jitter_to_projection(proj: &mut Mat4, jitter: [f32; 2], width: f32, height: f32) {
    // Convert pixel offset to NDC (-1 to 1 range)
    let jitter_x = jitter[0] * 2.0 / width;
    let jitter_y = jitter[1] * 2.0 / height;

    // For a perspective projection matrix (column-major):
    //   clip.x = cols[0][0] * x + cols[2][0] * z
    //   clip.y = cols[1][1] * y + cols[2][1] * z
    //   clip.w = cols[2][3] * z = -z
    //
    // After perspective divide: ndc.x = clip.x / clip.w
    //
    // To add sub-pixel jitter in NDC space, we modify cols[2][0] and cols[2][1]:
    //   clip.x' = clip.x + jitter_x * z
    //   ndc.x' = (clip.x + jitter_x * z) / (-z) = ndc.x - jitter_x
    //
    // So we add the jitter to the 3rd column (index 2) of the projection matrix.
    let cols = proj.to_cols_array_2d();
    let mut new_cols = cols;
    new_cols[2][0] += jitter_x;
    new_cols[2][1] += jitter_y;
    *proj = Mat4::from_cols_array_2d(&new_cols);
}

/// Texture formats for AAA-style TAA infrastructure.
///
/// These formats are chosen for maximum compatibility across GPUs:
/// - Storage textures require specific format support (not all formats work)
/// - `Rgba16Float` is widely supported for storage binding
/// - `Rg16Float` is NOT guaranteed for storage (use as render attachment only)
pub mod texture_formats {
    use wgpu::TextureFormat;

    /// HDR color texture format (history and output).
    /// `Rgba16Float` is widely supported for both storage and render attachment.
    pub const COLOR_HDR: TextureFormat = TextureFormat::Rgba16Float;

    /// Linear depth texture format (`R32Float` for precision).
    /// Used as render attachment, read as sampled texture.
    pub const DEPTH_LINEAR: TextureFormat = TextureFormat::R32Float;

    /// Normal buffer format (xyz in [-1,1]).
    /// Used as render attachment, read as sampled texture.
    pub const NORMAL: TextureFormat = TextureFormat::Rgba16Float;

    /// Motion vectors format (2D UV-space motion).
    /// Written as render attachment in `GBuffer` pass, read as sampled texture in TAA.
    /// `Rg16Float` is fine here since we don't need storage binding for motion vectors.
    pub const MOTION: TextureFormat = TextureFormat::Rg16Float;

    /// Moments texture format (E[Y], E[Y²] for variance tracking).
    /// Uses `Rgba16Float` for guaranteed storage texture compatibility.
    /// Stores moments in .xy channels, .zw unused.
    pub const MOMENTS: TextureFormat = TextureFormat::Rgba16Float;

    /// Reactive mask format (single channel, 0-1).
    /// Used as render attachment, read as sampled texture.
    pub const REACTIVE: TextureFormat = TextureFormat::R8Unorm;

    /// Checks if a texture format supports storage write on this device.
    ///
    /// Use this for runtime format selection when optimal formats may not be available.
    ///
    /// # Example
    /// ```ignore
    /// if texture_formats::supports_storage_write(&device, TextureFormat::Rg16Float) {
    ///     // Use optimal Rg16Float
    /// } else {
    ///     // Fall back to Rgba16Float
    /// }
    /// ```
    #[inline]
    #[must_use]
    pub fn supports_storage_write(device: &wgpu::Device, format: TextureFormat) -> bool {
        let features = device.features();
        let format_features = format.guaranteed_format_features(features);
        format_features
            .allowed_usages
            .contains(wgpu::TextureUsages::STORAGE_BINDING)
    }
}

/// TAA render pipeline.
///
/// This pipeline implements temporal anti-aliasing using history accumulation
/// with motion vector reprojection and neighborhood clamping.
///
/// # AAA-Style Features
///
/// The pipeline supports full AAA-grade TAA when all optional textures are provided:
/// - **Linear depth** (`R32Float`) - For depth-based disocclusion detection
/// - **Normals** (`Rgba16Float`) - For normal-based disocclusion detection
/// - **Moments** (`Rg16Float`) - For temporal variance tracking (E[Y], E[Y²])
/// - **Reactive mask** (`R8Unorm`) - For particles/transparents (bypass TAA)
///
/// # Basic Bind Group Layout
///
/// - Group 0, Binding 0: Current frame texture (`texture_2d`<f32>)
/// - Group 0, Binding 1: History frame texture (`texture_2d`<f32>)
/// - Group 0, Binding 2: Motion vectors texture (`texture_2d`<f32>)
/// - Group 0, Binding 3: Linear sampler
/// - Group 0, Binding 4: TAA params uniform buffer
///
/// # Extended Bind Group Layout (AAA mode)
///
/// - Group 0, Binding 5: Current depth linear (`texture_2d`<f32>)
/// - Group 0, Binding 6: History depth linear (`texture_2d`<f32>)
/// - Group 0, Binding 7: Current normals (`texture_2d`<f32>)
/// - Group 0, Binding 8: History normals (`texture_2d`<f32>)
/// - Group 0, Binding 9: History moments (`texture_2d`<f32>)
/// - Group 0, Binding 10: Current reactive mask (`texture_2d`<f32>)
/// - Group 0, Binding 11: Point sampler
///
/// # Usage
///
/// ```ignore
/// // Create pipeline once at initialization
/// let taa = TaaPipeline::new(&device, &queue, width, height, &TaaSettings::default());
///
/// // Each frame:
/// // 1. Get jitter and apply to projection matrix
/// let jitter = taa.get_jitter_offset(frame_count);
///
/// // 2. Render scene (current frame goes to taa.current_view())
///
/// // 3. Apply TAA resolve (depth and normal are optional for AAA-style disocclusion)
/// taa.render(&device, &mut encoder, &queue, &current_frame, None, None, Some(&motion_vectors));
///
/// // 4. Use taa.output_view() as input to next post-process stage
/// ```
pub struct TaaPipeline {
    // =========================================================================
    // Compute Pipeline
    // =========================================================================
    /// Compute pipeline for AAA-style TAA resolve.
    pub pipeline: wgpu::ComputePipeline,
    /// Bind group layout for inputs (group 0): textures + samplers.
    pub input_layout: BindGroupLayout,
    /// Bind group layout for outputs (group 1): storage textures.
    pub output_layout: BindGroupLayout,
    /// Bind group layout for uniforms (group 2): params buffer.
    pub params_layout: BindGroupLayout,

    // =========================================================================
    // Core textures
    // =========================================================================
    /// History buffer textures (ping-pong).
    history_textures: [Texture; 2],
    /// History buffer texture views.
    history_views: [TextureView; 2],
    /// Current history buffer index (0 or 1).
    current_history: usize,
    /// Motion vectors texture.
    motion_texture: Texture,
    /// Motion vectors texture view.
    motion_view: TextureView,

    // =========================================================================
    // AAA-style textures
    // =========================================================================
    /// Linear depth textures (ping-pong for disocclusion detection).
    /// Format: `R32Float`
    depth_textures: [Texture; 2],
    /// Linear depth texture views.
    depth_views: [TextureView; 2],

    /// Normal textures (ping-pong for disocclusion detection).
    /// Format: `Rgba16Float`, stores xyz in [-1,1]
    normal_textures: [Texture; 2],
    /// Normal texture views.
    normal_views: [TextureView; 2],

    /// Moments textures (ping-pong for temporal variance).
    /// Format: `Rg16Float`, stores (E[Y], E[Y²])
    moments_textures: [Texture; 2],
    /// Moments texture views.
    moments_views: [TextureView; 2],

    /// Reactive mask texture (for particles/transparents).
    /// Format: `R8Unorm`, 0=normal TAA, 1=bypass TAA
    reactive_texture: Texture,
    /// Reactive mask texture view.
    reactive_view: TextureView,

    // =========================================================================
    // Samplers
    // =========================================================================
    /// Linear sampler for color history (bilinear interpolation).
    pub sampler: Sampler,
    /// Point sampler for motion/depth/normal (nearest, no edge bleed).
    pub point_sampler: Sampler,

    // =========================================================================
    // State
    // =========================================================================
    /// Uniform buffer for TAA parameters.
    pub params_buffer: Buffer,
    /// Current TAA settings.
    pub settings: TaaSettings,
    /// Jitter sequence index.
    jitter_index: u32,
    /// Pre-computed jitter sequence.
    jitter_sequence: Vec<[f32; 2]>,
    /// Current width.
    width: u32,
    /// Current height.
    height: u32,
}

impl TaaPipeline {
    /// Creates a new TAA compute pipeline.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue (for initializing textures)
    /// * `width` - Initial render target width
    /// * `height` - Initial render target height
    /// * `settings` - TAA configuration settings
    ///
    /// # Returns
    ///
    /// A configured TAA pipeline ready for rendering.
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        settings: &TaaSettings,
    ) -> Self {
        // =====================================================================
        // Input Bind Group Layout (Group 0)
        // =====================================================================
        let input_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("TAA Input Bind Group Layout"),
            entries: &[
                // binding 0: curr_color_hdr
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 1: curr_depth_lin
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 2: curr_normal
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 3: curr_motion
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 4: curr_reactive
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 5: hist_color_hdr
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 6: hist_depth_lin
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 7: hist_normal
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 8: hist_moments
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // binding 9: samp_linear
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // binding 10: samp_point
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        });

        // =====================================================================
        // Output Bind Group Layout (Group 1)
        // =====================================================================
        let output_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("TAA Output Bind Group Layout"),
            entries: &[
                // binding 0: out_color_hdr (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: texture_formats::COLOR_HDR,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                // binding 1: out_moments (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: texture_formats::MOMENTS,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });

        // =====================================================================
        // Params Bind Group Layout (Group 2)
        // =====================================================================
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("TAA Params Bind Group Layout"),
            entries: &[
                // binding 0: params uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // =====================================================================
        // Compute Pipeline
        // =====================================================================
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("TAA Pipeline Layout"),
            bind_group_layouts: &[&input_layout, &output_layout, &params_layout],
            immediate_size: 0,
        });

        let shader_module = shader::create_shader_module(device, TAA_SHADER, "TAA Compute Shader");

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("TAA Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        // =====================================================================
        // Samplers
        // =====================================================================
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("TAA Linear Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        });

        // Create params uniform buffer
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("TAA Params Buffer"),
            size: std::mem::size_of::<TaaParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create history textures (ping-pong buffers)
        let history_textures = [
            Self::create_history_texture(device, width, height, 0),
            Self::create_history_texture(device, width, height, 1),
        ];
        let history_views = [
            history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create motion vectors texture and initialize to zero
        // (zero motion = sample history at same UV, correct for static scenes)
        let motion_texture = Self::create_motion_texture(device, width, height);
        Self::clear_motion_texture(queue, &motion_texture, width, height);
        let motion_view = motion_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // =====================================================================
        // AAA-Style Textures
        // =====================================================================

        // Create linear depth textures (ping-pong for disocclusion detection)
        let depth_textures = [
            Self::create_depth_texture(device, width, height, 0),
            Self::create_depth_texture(device, width, height, 1),
        ];
        Self::clear_texture_r32(queue, &depth_textures[0], width, height);
        Self::clear_texture_r32(queue, &depth_textures[1], width, height);
        let depth_views = [
            depth_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            depth_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create normal textures (ping-pong for disocclusion detection)
        let normal_textures = [
            Self::create_normal_texture(device, width, height, 0),
            Self::create_normal_texture(device, width, height, 1),
        ];
        Self::clear_texture_rgba16(queue, &normal_textures[0], width, height);
        Self::clear_texture_rgba16(queue, &normal_textures[1], width, height);
        let normal_views = [
            normal_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            normal_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create moments textures (ping-pong for temporal variance)
        // Uses Rgba16Float for storage compatibility (moments stored in .xy)
        let moments_textures = [
            Self::create_moments_texture(device, width, height, 0),
            Self::create_moments_texture(device, width, height, 1),
        ];
        Self::clear_texture_rgba16(queue, &moments_textures[0], width, height);
        Self::clear_texture_rgba16(queue, &moments_textures[1], width, height);
        let moments_views = [
            moments_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            moments_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Create reactive mask texture (for particles/transparents)
        let reactive_texture = Self::create_reactive_texture(device, width, height);
        Self::clear_texture_r8(queue, &reactive_texture, width, height);
        let reactive_view = reactive_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create point sampler for motion/depth/normal (prevents edge bleeding)
        let point_sampler = Self::create_point_sampler(device);

        // Pre-compute jitter sequence
        let jitter_sequence: Vec<[f32; 2]> = (0..settings.jitter_samples)
            .map(|i| get_jitter_offset(i, settings.jitter_samples))
            .collect();

        Self {
            pipeline,
            input_layout,
            output_layout,
            params_layout,
            // Core textures
            history_textures,
            history_views,
            current_history: 0,
            motion_texture,
            motion_view,
            // AAA-style textures
            depth_textures,
            depth_views,
            normal_textures,
            normal_views,
            moments_textures,
            moments_views,
            reactive_texture,
            reactive_view,
            // Samplers
            sampler,
            point_sampler,
            // State
            params_buffer,
            settings: *settings,
            jitter_index: 0,
            jitter_sequence,
            width,
            height,
        }
    }

    // =========================================================================
    // Texture Creation Helpers
    // =========================================================================

    /// Creates a history texture for TAA accumulation.
    fn create_history_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("TAA History Texture {index}")),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING // For compute shader output
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// Creates a motion vectors texture.
    fn create_motion_texture(device: &Device, width: u32, height: u32) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("TAA Motion Vectors Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture_formats::MOTION,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST, // Allow clearing to zero
            view_formats: &[],
        })
    }

    /// Creates a linear depth texture (`R32Float`).
    ///
    /// Used for depth-based disocclusion detection in AAA-style TAA.
    fn create_depth_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("TAA Linear Depth Texture {index}")),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture_formats::DEPTH_LINEAR,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// Creates a normal texture (`Rgba16Float`).
    ///
    /// Stores view-space normals xyz in [-1,1] for disocclusion detection.
    fn create_normal_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("TAA Normal Texture {index}")),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture_formats::NORMAL,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// Creates a moments texture (`Rgba16Float` for storage compatibility).
    ///
    /// Stores temporal moments (E[Y], E[Y²]) in .xy for variance-guided clamping.
    fn create_moments_texture(device: &Device, width: u32, height: u32, index: usize) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("TAA Moments Texture {index}")),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture_formats::MOMENTS,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING // For compute shader output
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// Creates a reactive mask texture (`R8Unorm`).
    ///
    /// Used to mark pixels that should bypass TAA (particles, transparents).
    fn create_reactive_texture(device: &Device, width: u32, height: u32) -> Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("TAA Reactive Mask Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture_formats::REACTIVE,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// Creates a point (nearest) sampler for motion/depth/normal.
    ///
    /// Using nearest sampling for these textures prevents edge bleeding.
    fn create_point_sampler(device: &Device) -> Sampler {
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("TAA Point Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        })
    }

    // =========================================================================
    // Texture Clearing Helpers
    // =========================================================================

    /// Clears the motion vectors texture to zero.
    ///
    /// This should be called when no motion vectors are available (static scene).
    /// Zero motion vectors mean history is sampled at the same UV.
    fn clear_motion_texture(queue: &Queue, texture: &Texture, width: u32, height: u32) {
        Self::clear_texture_rg16(queue, texture, width, height);
    }

    /// Clears a texture with `Rg16Float` or similar 4-byte-per-pixel format to zero.
    fn clear_texture_rg16(queue: &Queue, texture: &Texture, width: u32, height: u32) {
        let bytes_per_pixel = 4u32;
        let row_bytes = width * bytes_per_pixel;
        // WebGPU requires rows to be aligned to 256 bytes
        let aligned_row_bytes = (row_bytes + 255) & !255;
        let total_size = (aligned_row_bytes * height) as usize;

        let zeros = vec![0u8; total_size];

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned_row_bytes),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Clears a texture with `R32Float` format to zero.
    fn clear_texture_r32(queue: &Queue, texture: &Texture, width: u32, height: u32) {
        let bytes_per_pixel = 4u32; // R32Float = 4 bytes
        let row_bytes = width * bytes_per_pixel;
        let aligned_row_bytes = (row_bytes + 255) & !255;
        let total_size = (aligned_row_bytes * height) as usize;

        let zeros = vec![0u8; total_size];

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned_row_bytes),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Clears a texture with `Rgba16Float` format to zero.
    fn clear_texture_rgba16(queue: &Queue, texture: &Texture, width: u32, height: u32) {
        let bytes_per_pixel = 8u32; // Rgba16Float = 8 bytes
        let row_bytes = width * bytes_per_pixel;
        let aligned_row_bytes = (row_bytes + 255) & !255;
        let total_size = (aligned_row_bytes * height) as usize;

        let zeros = vec![0u8; total_size];

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned_row_bytes),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Clears a texture with `R8Unorm` format to zero.
    fn clear_texture_r8(queue: &Queue, texture: &Texture, width: u32, height: u32) {
        let bytes_per_pixel = 1u32; // R8Unorm = 1 byte
        let row_bytes = width * bytes_per_pixel;
        let aligned_row_bytes = (row_bytes + 255) & !255;
        let total_size = (aligned_row_bytes * height) as usize;

        let zeros = vec![0u8; total_size];

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &zeros,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned_row_bytes),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Resizes the TAA pipeline for a new render target size.
    ///
    /// Call this when the window or render target is resized.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `queue` - The WebGPU queue (for initializing textures)
    /// * `width` - New render target width
    /// * `height` - New render target height
    pub fn resize(&mut self, device: &Device, queue: &Queue, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        if self.width == width && self.height == height {
            return;
        }

        self.width = width;
        self.height = height;

        // Recreate history textures
        self.history_textures = [
            Self::create_history_texture(device, width, height, 0),
            Self::create_history_texture(device, width, height, 1),
        ];
        self.history_views = [
            self.history_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.history_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate motion texture and initialize to zero
        self.motion_texture = Self::create_motion_texture(device, width, height);
        Self::clear_motion_texture(queue, &self.motion_texture, width, height);
        self.motion_view = self
            .motion_texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // =====================================================================
        // Recreate AAA-style textures
        // =====================================================================

        // Recreate linear depth textures
        self.depth_textures = [
            Self::create_depth_texture(device, width, height, 0),
            Self::create_depth_texture(device, width, height, 1),
        ];
        Self::clear_texture_r32(queue, &self.depth_textures[0], width, height);
        Self::clear_texture_r32(queue, &self.depth_textures[1], width, height);
        self.depth_views = [
            self.depth_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.depth_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate normal textures
        self.normal_textures = [
            Self::create_normal_texture(device, width, height, 0),
            Self::create_normal_texture(device, width, height, 1),
        ];
        Self::clear_texture_rgba16(queue, &self.normal_textures[0], width, height);
        Self::clear_texture_rgba16(queue, &self.normal_textures[1], width, height);
        self.normal_views = [
            self.normal_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.normal_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate moments textures (Rgba16Float for storage compatibility)
        self.moments_textures = [
            Self::create_moments_texture(device, width, height, 0),
            Self::create_moments_texture(device, width, height, 1),
        ];
        Self::clear_texture_rgba16(queue, &self.moments_textures[0], width, height);
        Self::clear_texture_rgba16(queue, &self.moments_textures[1], width, height);
        self.moments_views = [
            self.moments_textures[0].create_view(&wgpu::TextureViewDescriptor::default()),
            self.moments_textures[1].create_view(&wgpu::TextureViewDescriptor::default()),
        ];

        // Recreate reactive mask texture
        self.reactive_texture = Self::create_reactive_texture(device, width, height);
        Self::clear_texture_r8(queue, &self.reactive_texture, width, height);
        self.reactive_view = self
            .reactive_texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Reset history index on resize (history is invalidated)
        self.current_history = 0;
        self.jitter_index = 0;
    }

    /// Returns the current jitter offset for camera projection.
    ///
    /// Call this at the start of each frame before rendering the scene.
    /// The returned offset should be applied to the projection matrix.
    ///
    /// # Returns
    ///
    /// A 2D jitter offset in pixels (range [-0.5, 0.5]).
    #[must_use]
    pub fn get_current_jitter(&self) -> [f32; 2] {
        if self.settings.enabled {
            self.jitter_sequence[self.jitter_index as usize % self.jitter_sequence.len()]
        } else {
            [0.0, 0.0]
        }
    }

    /// Returns the motion vectors texture view.
    ///
    /// The PBR shader should write motion vectors to this texture.
    #[must_use]
    pub fn motion_view(&self) -> &TextureView {
        &self.motion_view
    }

    /// Returns the output (resolved) texture view.
    ///
    /// This is the TAA result that should be passed to the next post-process stage.
    #[must_use]
    pub fn output_view(&self) -> &TextureView {
        // The output is written to the "other" history buffer
        &self.history_views[(self.current_history + 1) % 2]
    }

    /// Returns the history texture view that will be read during resolve.
    #[must_use]
    pub fn history_read_view(&self) -> &TextureView {
        &self.history_views[self.current_history]
    }

    /// Returns the history texture view that will be written during resolve.
    #[must_use]
    pub fn history_write_view(&self) -> &TextureView {
        &self.history_views[(self.current_history + 1) % 2]
    }

    // =========================================================================
    // AAA-Style Texture Accessors
    // =========================================================================

    /// Returns the current linear depth texture view (for writing by PBR shader).
    ///
    /// The PBR shader should write linear depth to this texture for AAA-style TAA.
    #[must_use]
    pub fn depth_write_view(&self) -> &TextureView {
        // Current frame writes to the "write" buffer (opposite of read)
        &self.depth_views[(self.current_history + 1) % 2]
    }

    /// Returns the history linear depth texture view (for reading during resolve).
    #[must_use]
    pub fn depth_read_view(&self) -> &TextureView {
        &self.depth_views[self.current_history]
    }

    /// Returns the current normal texture view (for writing by PBR shader).
    ///
    /// The PBR shader should write view-space normals to this texture for AAA-style TAA.
    #[must_use]
    pub fn normal_write_view(&self) -> &TextureView {
        &self.normal_views[(self.current_history + 1) % 2]
    }

    /// Returns the history normal texture view (for reading during resolve).
    #[must_use]
    pub fn normal_read_view(&self) -> &TextureView {
        &self.normal_views[self.current_history]
    }

    /// Returns the current moments texture view (for writing during resolve).
    ///
    /// The TAA resolve writes updated moments (E[Y], E[Y²]) to this texture.
    #[must_use]
    pub fn moments_write_view(&self) -> &TextureView {
        &self.moments_views[(self.current_history + 1) % 2]
    }

    /// Returns the history moments texture view (for reading during resolve).
    #[must_use]
    pub fn moments_read_view(&self) -> &TextureView {
        &self.moments_views[self.current_history]
    }

    /// Returns the reactive mask texture view.
    ///
    /// Particles, transparents, and other effects that should bypass TAA
    /// can write their mask value here (0=normal TAA, 1=bypass TAA).
    #[must_use]
    pub fn reactive_view(&self) -> &TextureView {
        &self.reactive_view
    }

    /// Returns the point sampler (for motion/depth/normal sampling).
    ///
    /// Use this sampler when sampling motion vectors, depth, or normals
    /// to prevent edge bleeding artifacts.
    #[must_use]
    pub fn point_sampler(&self) -> &Sampler {
        &self.point_sampler
    }

    /// Returns the linear sampler (for color history sampling).
    #[must_use]
    pub fn linear_sampler(&self) -> &Sampler {
        &self.sampler
    }

    /// Updates the TAA settings.
    pub fn update_settings(&mut self, settings: TaaSettings) {
        // Regenerate jitter sequence if sample count changed
        if settings.jitter_samples != self.settings.jitter_samples {
            self.jitter_sequence = (0..settings.jitter_samples)
                .map(|i| get_jitter_offset(i, settings.jitter_samples))
                .collect();
        }
        self.settings = settings;
    }

    /// Creates bind groups for TAA compute shader.
    ///
    /// Returns (`input_bind_group`, `output_bind_group`, `params_bind_group`).
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `current_frame` - The current frame's HDR texture view
    /// * `current_depth` - The current frame's linear depth view (optional, uses internal)
    /// * `current_normal` - The current frame's normal view (optional, uses internal)
    /// * `motion_view` - The motion vectors texture view (optional, uses internal)
    ///
    /// # Returns
    ///
    /// A tuple of (input, output, params) bind groups for compute dispatch.
    #[must_use]
    pub fn create_bind_groups(
        &self,
        device: &Device,
        current_frame: &TextureView,
        current_depth: Option<&TextureView>,
        current_normal: Option<&TextureView>,
        motion_view: Option<&TextureView>,
    ) -> (BindGroup, BindGroup, BindGroup) {
        // Input bind group (group 0): all input textures + samplers
        let input_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("TAA Input Bind Group"),
            layout: &self.input_layout,
            entries: &[
                // binding 0: curr_color_hdr
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(current_frame),
                },
                // binding 1: curr_depth_lin
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        current_depth.unwrap_or(self.depth_write_view()),
                    ),
                },
                // binding 2: curr_normal
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        current_normal.unwrap_or(self.normal_write_view()),
                    ),
                },
                // binding 3: curr_motion
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        motion_view.unwrap_or(&self.motion_view),
                    ),
                },
                // binding 4: curr_reactive
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.reactive_view),
                },
                // binding 5: hist_color_hdr
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(self.history_read_view()),
                },
                // binding 6: hist_depth_lin
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(self.depth_read_view()),
                },
                // binding 7: hist_normal
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(self.normal_read_view()),
                },
                // binding 8: hist_moments
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(self.moments_read_view()),
                },
                // binding 9: samp_linear
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                // binding 10: samp_point
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::Sampler(&self.point_sampler),
                },
            ],
        });

        // Output bind group (group 1): storage textures for compute output
        let output_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("TAA Output Bind Group"),
            layout: &self.output_layout,
            entries: &[
                // binding 0: out_color_hdr
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(self.history_write_view()),
                },
                // binding 1: out_moments
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(self.moments_write_view()),
                },
            ],
        });

        // Params bind group (group 2): uniform buffer
        let params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("TAA Params Bind Group"),
            layout: &self.params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.params_buffer.as_entire_binding(),
            }],
        });

        (input_bind_group, output_bind_group, params_bind_group)
    }

    /// Renders TAA resolve pass using compute shader.
    ///
    /// Takes the current HDR frame and motion vectors, blends with history,
    /// and produces a temporally anti-aliased result.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `encoder` - Command encoder for recording compute passes
    /// * `queue` - The WebGPU queue for buffer updates
    /// * `current_frame` - The current frame's HDR texture view
    /// * `current_depth` - The current frame's linear depth view (optional)
    /// * `current_normal` - The current frame's normal view (optional)
    /// * `motion_view` - The motion vectors texture view (optional, uses internal if None)
    ///
    /// # Returns
    ///
    /// A reference to the resolved output texture view.
    pub fn render<'a>(
        &'a mut self,
        device: &Device,
        encoder: &mut wgpu::CommandEncoder,
        queue: &Queue,
        current_frame: &TextureView,
        current_depth: Option<&TextureView>,
        current_normal: Option<&TextureView>,
        motion_view: Option<&TextureView>,
    ) -> &'a TextureView {
        if !self.settings.enabled {
            // TAA disabled - just return current frame
            // Note: In practice, caller should check settings.enabled
            return &self.history_views[0];
        }

        // Update params buffer
        let params = TaaParams::new(&self.settings, self.width, self.height);
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

        // Create bind groups for compute shader
        let (input_bind_group, output_bind_group, params_bind_group) = self.create_bind_groups(
            device,
            current_frame,
            current_depth,
            current_normal,
            motion_view,
        );

        // Calculate workgroup count (8x8 workgroups)
        let workgroup_x = self.width.div_ceil(8);
        let workgroup_y = self.height.div_ceil(8);

        // Begin compute pass
        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("TAA Resolve Compute Pass"),
                timestamp_writes: None,
            });

            compute_pass.set_pipeline(&self.pipeline);
            compute_pass.set_bind_group(0, &input_bind_group, &[]);
            compute_pass.set_bind_group(1, &output_bind_group, &[]);
            compute_pass.set_bind_group(2, &params_bind_group, &[]);
            compute_pass.dispatch_workgroups(workgroup_x, workgroup_y, 1);
        }

        // Swap history buffers for next frame
        self.current_history = (self.current_history + 1) % 2;

        // Advance jitter index
        self.jitter_index = (self.jitter_index + 1) % self.settings.jitter_samples;

        // Return the output view (which is now the "read" view for next frame)
        &self.history_views[self.current_history]
    }

    /// Returns the current width.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the current height.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the current settings.
    #[must_use]
    pub fn settings(&self) -> &TaaSettings {
        &self.settings
    }

    /// Returns whether TAA is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.settings.enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_halton_sequence() {
        // Halton(1, 2) = 1/2 = 0.5
        assert!((halton(1, 2) - 0.5).abs() < 0.0001);
        // Halton(2, 2) = 1/4 = 0.25
        assert!((halton(2, 2) - 0.25).abs() < 0.0001);
        // Halton(3, 2) = 1/2 + 1/4 = 0.75
        assert!((halton(3, 2) - 0.75).abs() < 0.0001);

        // Halton(1, 3) = 1/3 ~ 0.333
        assert!((halton(1, 3) - 1.0 / 3.0).abs() < 0.0001);
        // Halton(2, 3) = 2/3 ~ 0.667
        assert!((halton(2, 3) - 2.0 / 3.0).abs() < 0.0001);
    }

    #[test]
    fn test_jitter_offset_range() {
        for i in 0..16 {
            let jitter = get_jitter_offset(i, 8);
            assert!(jitter[0] >= -0.5 && jitter[0] < 0.5);
            assert!(jitter[1] >= -0.5 && jitter[1] < 0.5);
        }
    }

    #[test]
    fn test_taa_settings_default() {
        let settings = TaaSettings::default();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, DEFAULT_JITTER_SAMPLES);
        // Check AAA-style parameters
        assert!((settings.feedback_min - DEFAULT_FEEDBACK_MIN).abs() < 0.001);
        assert!((settings.feedback_max - DEFAULT_FEEDBACK_MAX).abs() < 0.001);
        assert!((settings.clip_k - DEFAULT_CLIP_K).abs() < 0.001);
        assert!((settings.motion_sensitivity - DEFAULT_MOTION_SENSITIVITY).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_disabled() {
        let settings = TaaSettings::disabled();
        assert!(!settings.enabled);
    }

    #[test]
    fn test_taa_settings_quality() {
        let settings = TaaSettings::quality();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, 16);
        // Quality should have higher feedback max
        assert!(settings.feedback_max > DEFAULT_FEEDBACK_MAX);
        // Quality should have more permissive clipping
        assert!(settings.clip_k > DEFAULT_CLIP_K);
    }

    #[test]
    fn test_taa_settings_performance() {
        let settings = TaaSettings::performance();
        assert!(settings.enabled);
        assert_eq!(settings.jitter_samples, 4);
        // Performance should have lower feedback max for faster convergence
        assert!(settings.feedback_max < DEFAULT_FEEDBACK_MAX);
        // Performance should have higher motion sensitivity
        assert!(settings.motion_sensitivity > DEFAULT_MOTION_SENSITIVITY);
    }

    #[test]
    fn test_taa_settings_anti_ghosting() {
        let settings = TaaSettings::anti_ghosting();
        assert!(settings.enabled);
        // Anti-ghosting should have tighter clipping
        assert!(settings.clip_k < DEFAULT_CLIP_K);
        // And higher motion sensitivity
        assert!(settings.motion_sensitivity > DEFAULT_MOTION_SENSITIVITY);
        // And stricter normal threshold
        assert!(settings.normal_dot_min > DEFAULT_NORMAL_DOT_MIN);
    }

    #[test]
    fn test_taa_settings_builder() {
        let settings = TaaSettings::default()
            .with_enabled(false)
            .with_jitter_samples(16)
            .with_feedback(0.03, 0.97)
            .with_clipping(1.5, 2.0)
            .with_motion_sensitivity(0.15);

        assert!(!settings.enabled);
        assert_eq!(settings.jitter_samples, 16);
        assert!((settings.feedback_min - 0.03).abs() < 0.001);
        assert!((settings.feedback_max - 0.97).abs() < 0.001);
        assert!((settings.clip_k - 1.5).abs() < 0.001);
        assert!((settings.clip_k_hist - 2.0).abs() < 0.001);
        assert!((settings.motion_sensitivity - 0.15).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_clamping() {
        let settings = TaaSettings::default()
            .with_jitter_samples(0) // Should be clamped to 1
            .with_feedback(2.0, 2.0) // Should be clamped to 1.0
            .with_clipping(0.1, 0.1); // Should be clamped to 0.5

        assert_eq!(settings.jitter_samples, 1);
        assert!((settings.feedback_max - 1.0).abs() < 0.001);
        assert!((settings.clip_k - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_taa_settings_legacy_api() {
        // Test that legacy methods still work via the helper functions
        let settings = TaaSettings::default();
        // feedback_factor() should return feedback_max
        assert!((settings.feedback_factor() - settings.feedback_max).abs() < 0.001);
        // variance_gamma() should return clip_k
        assert!((settings.variance_gamma() - settings.clip_k).abs() < 0.001);
    }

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
        assert!((params.normal_dot_min - DEFAULT_NORMAL_DOT_MIN).abs() < 0.001);
    }

    #[test]
    fn test_apply_jitter_to_projection() {
        let mut proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let original = proj;

        apply_jitter_to_projection(&mut proj, [0.0, 0.0], 1920.0, 1080.0);

        // Zero jitter should not change the matrix (within floating point precision)
        for i in 0..4 {
            for j in 0..4 {
                assert!(
                    (proj.col(i)[j] - original.col(i)[j]).abs() < 0.0001,
                    "Matrix changed with zero jitter at ({}, {})",
                    i,
                    j
                );
            }
        }
    }

    #[test]
    fn test_apply_jitter_to_projection_modifies_z_column() {
        let mut proj = Mat4::perspective_rh(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let original_z = proj.col(2);

        apply_jitter_to_projection(&mut proj, [0.5, 0.5], 1920.0, 1080.0);

        // Column 2 (z-column) should be modified for perspective jitter
        let new_z = proj.col(2);
        assert!(
            (new_z[0] - original_z[0]).abs() > 0.0001,
            "col2[0] should change"
        );
        assert!(
            (new_z[1] - original_z[1]).abs() > 0.0001,
            "col2[1] should change"
        );
    }

    #[test]
    fn test_taa_settings_serialization() {
        let settings = TaaSettings::default()
            .with_jitter_samples(16)
            .with_feedback(0.03, 0.92)
            .with_clipping(1.5, 2.0)
            .with_motion_sensitivity(0.15);

        let json = serde_json::to_string(&settings).expect("Failed to serialize");
        let deserialized: TaaSettings = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(settings, deserialized);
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
