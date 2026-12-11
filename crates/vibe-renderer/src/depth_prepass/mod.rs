//! Depth prepass and Hierarchical-Z (HiZ) pyramid for the Vibe renderer.
//!
//! The HiZ pyramid is a mip-mapped depth buffer where each level contains
//! the minimum depth of a 2x2 region from the previous level. This enables:
//!
//! - Efficient screen-space ray marching (SSR)
//! - GPU occlusion culling
//! - Early depth rejection optimizations
//!
//! # Usage
//!
//! ```ignore
//! let hiz_pipeline = HizPyramidPipeline::new(&device);
//!
//! // Generate the pyramid from the depth buffer, in a texture with all its levels
//! hiz_pipeline.generate_from_texture(
//!     &mut encoder, &device, &queue, &mut bind_groups, &depth_view, &pyramid, width, height,
//! );
//! ```

mod hiz;

pub use hiz::{HizParams, HizPyramid, HizPyramidPipeline};

/// Format used for the HiZ pyramid texture.
///
/// Standard depth values crowd towards 1.0, where 16-bit floats are too coarse
/// to separate surfaces, so the pyramid keeps full 32-bit precision.
pub const HIZ_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// Workgroup size for HiZ compute shader.
pub const HIZ_WORKGROUP_SIZE: u32 = 8;
