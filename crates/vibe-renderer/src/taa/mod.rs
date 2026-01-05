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

mod bind_groups;
mod jitter;
mod pipeline;
mod resources;
mod settings;
mod uniforms;

// Re-export public items from submodules

// From jitter.rs
pub use jitter::{apply_jitter_to_projection, get_jitter_offset, halton};

// From pipeline.rs
pub use pipeline::{TaaPipeline, TAA_SHADER};

// From resources.rs
pub use resources::texture_formats;

// From settings.rs
pub use settings::{
    TaaSettings, DEFAULT_CLIP_K, DEFAULT_CLIP_K_HIST, DEFAULT_DEPTH_REJECT_ABS,
    DEFAULT_DEPTH_REJECT_REL, DEFAULT_FEEDBACK_FACTOR, DEFAULT_FEEDBACK_MAX, DEFAULT_FEEDBACK_MIN,
    DEFAULT_JITTER_SAMPLES, DEFAULT_LUMA_DIFF_SCALE, DEFAULT_MOTION_SENSITIVITY,
    DEFAULT_NORMAL_DOT_MIN, DEFAULT_REACTIVE_SCALE, DEFAULT_VARIANCE_GAMMA,
};

// From uniforms.rs
pub use uniforms::{TaaCameraUniform, TaaParams};
