//! Bloom Pass for HDR glow extraction and blur.
//!
//! The `BloomPass` extracts bright pixels from the HDR color buffer and applies
//! a multi-pass Gaussian blur to create a glowing halo around bright areas.
//! This pass integrates with the existing `BloomPipeline` from `bloom.rs`.
//!
//! # Algorithm
//!
//! 1. **Beside the picture**: Bodies that glow just outside it are drawn into a small picture
//! 2. **Extraction**: Pixels above the brightness threshold are extracted
//! 3. **Downsample**: Progressive downsampling with 13-tap Karis filter
//! 4. **Upsample**: Progressive upsampling with 9-tap tent filter and additive blend
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::BloomPass;
//!
//! let bloom_pass = BloomPass::new(&device, 1920, 1080, &BloomSettings::default(), true);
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

use crate::bloom::{BloomPipeline, BloomSettings};
use crate::pipeline_builder::Unmade;

use super::exposure_pass::create_exposure_buffer;
use super::node::{Node, NodeContext, NodeError, PassResources};

/// Bloom pass for HDR glow extraction and blur.
///
/// This pass wraps the existing `BloomPipeline` to integrate with the
/// render pass system. It processes the HDR color buffer and produces
/// a bloom texture that is combined with the scene during tonemapping.
///
/// # Performance
///
/// The bloom effect is relatively lightweight due to working at progressively
/// lower resolutions: the first level, a quarter of the pixels, has most of the work.
///
/// # Outputs
///
/// - `bloom_texture`: The bloom result texture at half source resolution
pub struct BloomPass {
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

impl BloomPass {
    /// Creates a new bloom pass.
    #[must_use]
    pub fn new(
        device: &Device,
        width: u32,
        height: u32,
        settings: &BloomSettings,
        smoothed: bool,
    ) -> Self {
        let pipeline = BloomPipeline::new(device, width, height, settings, smoothed);

        Self {
            pipeline: RwLock::new(pipeline),
            no_exposure: create_exposure_buffer(device),
            width,
            height,
        }
    }

    /// Takes new settings ([`BloomPipeline::update_settings`]) and keeps its pipelines.
    pub fn update_settings(&mut self, settings: &BloomSettings, smoothed: bool) {
        let pipeline = self.pipeline.get_mut();
        let pipeline = pipeline.expect("bloom pipeline lock poisoned");
        pipeline.update_settings(settings, smoothed);
    }
}

impl Node for BloomPass {
    fn name(&self) -> &str {
        "bloom"
    }

    fn unmade(&self, resources: &PassResources) -> Option<Unmade> {
        let pipeline = self.pipeline.read().expect("bloom pipeline lock poisoned");
        pipeline.unmade_beside(resources)
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        // Get the HDR color view
        let hdr_view = resources
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        // Execute the bloom pipeline using interior mutability
        let mut pipeline = self.pipeline.write().expect("bloom pipeline lock poisoned");
        let automatic = resources.outputs.borrow().exposure.clone();
        let exposure = automatic.as_deref().unwrap_or(&self.no_exposure);
        pipeline.draw_beside(ctx, resources, exposure)?;
        pipeline.render(ctx.device, ctx.bind_groups, ctx.encoder, hdr_view, exposure);

        // Get the bloom result as an Arc and register it with PassResources
        // so that TonemapPass can consume it
        let bloom_view_arc = pipeline.result_view_arc();

        // The tone mapping reads it.
        resources.outputs.borrow_mut().bloom = Some(bloom_view_arc);

        Ok(())
    }
}

impl std::fmt::Debug for BloomPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BloomPass")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}
