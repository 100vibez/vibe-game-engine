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
//! // Create HiZ pyramid
//! let hiz = HizPyramid::new(&device, width, height);
//! let hiz_pipeline = HizPyramidPipeline::new(&device);
//!
//! // Generate pyramid from depth buffer
//! hiz_pipeline.generate(&mut encoder, &device, &queue, &depth_view, &hiz);
//! ```

mod hiz;

pub use hiz::{HizParams, HizPyramid, HizPyramidPipeline};

/// Format used for the HiZ pyramid texture.
pub const HIZ_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Workgroup size for HiZ compute shader.
pub const HIZ_WORKGROUP_SIZE: u32 = 8;
