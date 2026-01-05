//! PBR (Physically Based Rendering) forward rendering pipeline.
//!
//! This module provides a complete PBR render pipeline with support for:
//! - Multiple light types (directional, point, spot)
//! - Metallic-roughness material workflow
//! - Cook-Torrance BRDF
//!
//! # Bind Group Layout
//!
//! - Group 0: Camera uniform (view, projection, `view_proj`, `camera_position`)
//! - Group 1: Lighting uniform (ambient, directional/point/spot lights)
//! - Group 2: Model uniform (transform, `normal_matrix`, PBR material properties)
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::PbrPipeline;
//!
//! let pbr_pipeline = PbrPipeline::new(
//!     &device,
//!     surface_format,
//!     Some(wgpu::TextureFormat::Depth32Float),
//! );
//!
//! // Create bind groups for rendering
//! let camera_bind_group = pbr_pipeline.create_camera_bind_group(&device, &camera_buffer);
//! let lighting_bind_group = pbr_pipeline.create_lighting_bind_group(&device, &lighting_buffer);
//! let model_bind_group = pbr_pipeline.create_model_bind_group(&device, &model_buffer);
//! ```

mod bindings;
mod forward;
mod indirect;
mod uniforms;

// Re-export public types to maintain API compatibility
pub use forward::{PbrPipeline, PBR_FORWARD_SHADER};
pub use indirect::{IndirectDrawCommand, PbrIndirectPipeline, PBR_INDIRECT_SHADER};
pub use uniforms::{CameraUniformPbr, ModelUniformPbr, ShadowDataUniform};
