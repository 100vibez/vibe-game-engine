//! PBR (Physically Based Rendering) forward rendering pipeline.
//!
//! This module provides a complete PBR render pipeline with support for:
//! - Multiple light types (directional, point, spot)
//! - Metallic-roughness material workflow
//! - Cook-Torrance BRDF
//! - Shadow mapping with PCF
//! - Image-Based Lighting (IBL)
//! - Atmospheric fog effects
//! - GPU-driven indirect rendering
//!
//! # Bind Group Layout
//!
//! - Group 0: Camera uniform (view, projection, `view_proj`, `camera_position`)
//! - Group 1: Lighting uniform (ambient, directional/point/spot lights)
//! - Group 2: Model uniform (transform, `normal_matrix`, PBR material properties)
//! - Group 3: Shadow data (shadow map, sampler, uniforms, contact shadows)
//! - Group 4: Material textures (base color, metallic-roughness, normal map)
//! - Group 5: IBL textures (BRDF LUT, irradiance map, prefilter map)
//! - Group 6: Fog uniform
//! - Group 7: GPU Scene storage buffers (indirect rendering only)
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
//!     true,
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

// Re-export public types from submodules
pub use bindings::{
    create_camera_bind_group, create_camera_bind_group_layout, create_fog_bind_group,
    create_fog_bind_group_layout, create_ibl_bind_group, create_ibl_bind_group_layout,
    create_lighting_bind_group, create_lighting_bind_group_layout,
    create_material_texture_bind_group, create_material_texture_bind_group_layout,
    create_model_bind_group, create_model_bind_group_layout, create_shadow_bind_group,
    create_shadow_bind_group_layout, FrameEffects, MaterialTextureViews,
};
pub use forward::{PbrPipeline, PBR_FORWARD_SHADER};
pub use indirect::{IndirectDrawCommand, PbrIndirectPipeline, PBR_INDIRECT_SHADER};
pub use uniforms::{CameraUniformPbr, ModelUniformPbr, ShadowDataUniform};
