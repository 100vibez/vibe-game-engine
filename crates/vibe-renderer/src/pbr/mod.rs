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
//! - Group 3: The shadows of the sun and contact shadows, when they are chosen
//! - Group 4: Material textures (base color, metallic-roughness, normal map)
//! - Group 5: IBL textures (BRDF LUT, irradiance map, prefilter map)
//! - Group 6: Fog, and ambient occlusion, the shadows of lamps and the probes when chosen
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
//!     SurfaceShader::default(),
//! );
//! let solid = pbr_pipeline.variant(&device, true, Drawing { double_sided: false, hides_repeats: false });
//! ```

mod bindings;
mod coat;
mod forward;
mod level_change;
mod surface_shader;
mod through;
mod uniforms;

// Re-export public types from submodules
pub(crate) use bindings::{
    camera_bind_group, fog_bind_group, lighting_bind_group, shadow_bind_group, FrameEffects,
    ShadowInputs,
};
pub use bindings::{
    create_camera_bind_group_layout, create_fog_bind_group_layout, create_ibl_bind_group,
    create_ibl_bind_group_layout, create_lighting_bind_group_layout,
    create_material_texture_bind_group, create_material_texture_bind_group_layout,
    create_shadow_bind_group_layout, MaterialTextureViews, SampledView,
};
pub use forward::PbrPipeline;
#[cfg(test)]
pub(crate) use surface_shader::REFLECTION_PROBES;
pub use surface_shader::{SurfaceEntry, SurfaceShader};
pub use uniforms::{CameraUniformPbr, ModelUniformPbr};
