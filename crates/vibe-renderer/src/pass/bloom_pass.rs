//! Bloom Pass for HDR glow extraction and blur.
//!
//! The `BloomPass` extracts bright pixels from the HDR color buffer and applies
//! a multi-pass Gaussian blur to create a glowing halo around bright areas.
//! This pass integrates with the existing `BloomPipeline` from `bloom.rs`.
//!
//! # Algorithm
//!
//! 1. **Extraction**: Pixels above the brightness threshold are extracted
//! 2. **Downsample**: Progressive downsampling with 13-tap Karis filter
//! 3. **Upsample**: Progressive upsampling with 9-tap tent filter and additive blend
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::BloomPass;
//!
//! let bloom_pass = BloomPass::new(&device, 1920, 1080);
//! ```
//!
//! # Inputs
//!
//! - `hdr_color`: HDR color buffer from main rendering
//!
//! # Outputs
//!
//! - `bloom_texture`: Blurred bloom result at half resolution

use std::sync::RwLock;

use wgpu::{Buffer, Device};

use super::frame_settings::FrameSettings;
use crate::bloom::{BloomPipeline, BloomSettings as BloomPipelineSettings};

use super::exposure_pass::create_exposure_buffer;
use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Bloom pass for HDR glow extraction and blur.
///
/// This pass wraps the existing `BloomPipeline` to integrate with the
/// render pass system. It processes the HDR color buffer and produces
/// a bloom texture that is combined with the scene during tonemapping.
///
/// # Performance
///
/// The bloom effect is relatively lightweight due to working at progressively
/// lower resolutions. With 5 mip levels, most work is done at 1/16 to 1/32
/// of the original resolution.
///
/// # Outputs
///
/// - `bloom_texture`: The bloom result texture at half source resolution
pub struct BloomPass {
    /// Whether bloom is enabled.
    enabled: bool,
    /// The underlying bloom pipeline (wrapped in RwLock for thread-safe interior mutability).
    /// This is needed because Node::run takes &self but BloomPipeline::render needs &mut self.
    pipeline: RwLock<BloomPipeline>,
    /// Leaves the light as it is, for when there is no automatic exposure.
    no_exposure: Buffer,
    /// Current render target width.
    width: u32,
    /// Current render target height.
    height: u32,
}

/// How much of the glow is added to the picture. Low, so that it does not cover the scene.
pub const BLOOM_INTENSITY: f32 = 0.04;

/// Only light above white glows, and there is no soft start below it.
fn pipeline_settings() -> BloomPipelineSettings {
    BloomPipelineSettings {
        threshold: 1.0,
        intensity: BLOOM_INTENSITY,
        knee: 0.0,
        mip_levels: 5,
    }
}

impl BloomPass {
    /// Creates a new bloom pass.
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let pipeline = BloomPipeline::new(device, width, height, &pipeline_settings());

        Self {
            enabled: true,
            pipeline: RwLock::new(pipeline),
            no_exposure: create_exposure_buffer(device),
            width,
            height,
        }
    }

    /// Sets whether bloom is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns whether bloom is enabled.
    #[must_use]
    pub fn is_bloom_enabled(&self) -> bool {
        self.enabled
    }
}

impl Node for BloomPass {
    fn name(&self) -> &str {
        "bloom"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        // Get the HDR color view
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        // Execute the bloom pipeline using interior mutability
        let mut pipeline = self.pipeline.write().expect("bloom pipeline lock poisoned");
        let automatic = resources.get_buffer(resources::EXPOSURE);
        let exposure = automatic.as_deref().unwrap_or(&self.no_exposure);
        let _bloom_result = pipeline.render(ctx.device, ctx.encoder, hdr_view, exposure);

        // Get the bloom result as an Arc and register it with PassResources
        // so that TonemapPass can consume it
        let bloom_view_arc = pipeline.result_view_arc();

        // Register the bloom output texture for subsequent passes (TonemapPass)
        // Uses interior mutability via add_texture_output
        resources.add_texture_output(resources::BLOOM_TEXTURE, bloom_view_arc);

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &FrameSettings) {
        self.enabled = settings.config.features.bloom;
    }

    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.pipeline
                .write()
                .expect("bloom pipeline lock poisoned")
                .resize(device, width, height);
        }
    }

    fn inputs(&self) -> Vec<&'static str> {
        vec![resources::HDR_COLOR]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::BLOOM_TEXTURE]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for BloomPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BloomPass")
            .field("enabled", &self.enabled)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bloom_pass_inputs_outputs() {
        assert_eq!(resources::HDR_COLOR, "hdr_color");
        assert_eq!(resources::BLOOM_TEXTURE, "bloom_texture");
    }

    #[test]
    fn bloom_is_weak_and_starts_at_white() {
        let settings = pipeline_settings();
        assert!((settings.intensity - BLOOM_INTENSITY).abs() < f32::EPSILON);
        assert!((settings.threshold - 1.0).abs() < f32::EPSILON);
        assert!(settings.knee.abs() < f32::EPSILON);
        assert_eq!(settings.mip_levels, 5);
    }
}
