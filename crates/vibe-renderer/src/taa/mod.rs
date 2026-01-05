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
//! let jitter = taa.get_current_jitter();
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

mod jitter;
mod pipeline;
mod resources;
mod settings;
mod uniforms;

// Re-export jitter functions
pub use jitter::{apply_jitter_to_projection, get_jitter_offset, halton};

// Re-export pipeline
pub use pipeline::{TaaPipeline, TAA_SHADER};

// Re-export resources and texture formats
pub use resources::texture_formats;

// Re-export settings and constants
pub use settings::{
    TaaSettings, DEFAULT_CLIP_K, DEFAULT_CLIP_K_HIST, DEFAULT_DEPTH_REJECT_ABS,
    DEFAULT_DEPTH_REJECT_REL, DEFAULT_FEEDBACK_FACTOR, DEFAULT_FEEDBACK_MAX, DEFAULT_FEEDBACK_MIN,
    DEFAULT_JITTER_SAMPLES, DEFAULT_LUMA_DIFF_SCALE, DEFAULT_MOTION_SENSITIVITY,
    DEFAULT_NORMAL_DOT_MIN, DEFAULT_REACTIVE_SCALE, DEFAULT_VARIANCE_GAMMA,
};

// Re-export uniforms
pub use uniforms::{TaaCameraUniform, TaaParams};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify all public types are accessible
        let _settings = TaaSettings::default();
        let _params = TaaParams::default();
        let _uniform = TaaCameraUniform::default();

        // Verify constants are accessible
        assert_eq!(DEFAULT_JITTER_SAMPLES, 8);
        assert!((DEFAULT_FEEDBACK_MIN - 0.05).abs() < 0.001);
        assert!((DEFAULT_FEEDBACK_MAX - 0.95).abs() < 0.001);
        assert!((DEFAULT_CLIP_K - 1.25).abs() < 0.001);
    }

    #[test]
    fn test_jitter_functions_exported() {
        let jitter = get_jitter_offset(0, 8);
        assert!(jitter[0] >= -0.5 && jitter[0] < 0.5);
        assert!(jitter[1] >= -0.5 && jitter[1] < 0.5);

        let h = halton(1, 2);
        assert!((h - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_texture_formats_exported() {
        use wgpu::TextureFormat;
        assert_eq!(texture_formats::COLOR_HDR, TextureFormat::Rgba16Float);
        assert_eq!(texture_formats::DEPTH_LINEAR, TextureFormat::R32Float);
        assert_eq!(texture_formats::MOTION, TextureFormat::Rg16Float);
    }
}
