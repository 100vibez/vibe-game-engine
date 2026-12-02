//! Bind group layouts and bind group creation for PBR pipelines.
//!
//! This module provides functions for creating bind group layouts and bind groups
//! used in both forward and indirect PBR rendering pipelines.

use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, Sampler, TextureView};

/// Creates a camera bind group layout for PBR rendering.
///
/// Layout: Group 0
/// - Binding 0: Camera uniform buffer (view, projection, `view_proj`, `camera_position`)
pub fn create_camera_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// Creates a lighting bind group layout for PBR rendering.
///
/// Layout: Group 1
/// - Binding 0: Lighting uniform buffer (ambient, directional, point, spot lights)
pub fn create_lighting_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// Creates a model bind group layout for PBR rendering.
///
/// Layout: Group 2
/// - Binding 0: Model uniform buffer (model matrix, normal matrix, PBR material properties)
pub fn create_model_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// Creates a shadow bind group layout for PBR rendering.
///
/// Layout: Group 3
/// - Binding 0: Shadow map texture (depth 2D) - legacy single shadow map
/// - Binding 1: Shadow sampler (comparison)
/// - Binding 2: Shadow data uniform
/// - Binding 3: Contact shadow uniform
/// - Binding 4: Depth texture for contact shadow ray marching (R32Float)
/// - Binding 5: Depth sampler
/// - Binding 6: CSM atlas texture (depth 2D) - cascaded shadow map atlas
/// - Binding 7: CSM sampler (comparison)
/// - Binding 8: CSM uniform buffer
pub fn create_shadow_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[
            // binding 0: shadow_texture (texture_depth_2d) - legacy single shadow map
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 1: shadow_sampler (sampler_comparison)
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                count: None,
            },
            // binding 2: shadow_data uniform
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // binding 3: contact_shadow uniform
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // binding 4: depth_texture for contact shadow ray marching
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 5: depth_sampler for contact shadow depth sampling
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            // binding 6: csm_atlas (texture_depth_2d) - cascaded shadow map atlas
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 7: csm_sampler (sampler_comparison)
            wgpu::BindGroupLayoutEntry {
                binding: 7,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                count: None,
            },
            // binding 8: csm_uniform buffer
            wgpu::BindGroupLayoutEntry {
                binding: 8,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

/// Creates a material texture bind group layout for PBR rendering.
///
/// Layout: Group 4
/// - Binding 0: Base color texture
/// - Binding 1: Metallic-roughness texture
/// - Binding 2: Normal map texture
/// - Binding 3: Material sampler
/// - Binding 4: Emissive texture
/// - Binding 5: Occlusion texture
pub fn create_material_texture_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[
            // binding 0: base_color_texture (texture_2d<f32>)
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 1: metallic_roughness_texture (texture_2d<f32>)
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 2: normal_texture (texture_2d<f32>)
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 3: material_sampler (sampler)
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            // binding 4: emissive_texture (texture_2d<f32>)
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 5: occlusion_texture (texture_2d<f32>)
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

/// Creates an IBL (Image-Based Lighting) bind group layout.
///
/// Layout: Group 5
/// - Binding 0: BRDF LUT texture
/// - Binding 1: BRDF LUT sampler
/// - Binding 2: Irradiance map (cube texture) for diffuse IBL
/// - Binding 3: IBL sampler
/// - Binding 4: Pre-filtered environment map (cube texture) for specular IBL
pub fn create_ibl_bind_group_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("IBL Bind Group Layout"),
        entries: &[
            // binding 0: brdf_lut (texture_2d<f32>)
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            // binding 1: brdf_lut_sampler (sampler)
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            // binding 2: irradiance_map (texture_cube<f32>) - for diffuse IBL
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::Cube,
                    multisampled: false,
                },
                count: None,
            },
            // binding 3: ibl_sampler (sampler) - for cube map sampling
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            // binding 4: prefilter_map (texture_cube<f32>) - pre-filtered environment map
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::Cube,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

/// Creates a fog bind group layout.
///
/// Layout: Group 6
/// - Binding 0: Fog uniform buffer
/// - Binding 1: Screen-space ambient occlusion texture
/// - Binding 2: Shadow maps of point and spot lights
/// - Binding 3: Uniform buffer for those shadow maps
pub fn create_fog_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

/// Creates a GPU scene storage buffer bind group layout for indirect rendering.
///
/// Layout: Group 7
/// - Binding 0: Object data (transforms) - storage buffer, read-only
/// - Binding 1: Object metadata - storage buffer, read-only
/// - Binding 2: Material data - storage buffer, read-only
/// - Binding 3: Visible indices from GPU culling - storage buffer, read-only
pub fn create_scene_storage_bind_group_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("PBR Indirect Scene Bind Group Layout"),
        entries: &[
            // Binding 0: Object data (transforms)
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // Binding 1: Object metadata
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // Binding 2: Materials
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // Binding 3: Visible indices (from GPU culling)
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

/// Creates an empty bind group layout (for reserved/unused slots).
pub fn create_empty_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[],
    })
}

// ============================================================================
// Bind Group Creation Functions
// ============================================================================

/// Creates a camera bind group.
pub fn create_camera_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    buffer: &Buffer,
    label: &str,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// Creates a lighting bind group.
pub fn create_lighting_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    buffer: &Buffer,
    label: &str,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// Creates a model bind group.
pub fn create_model_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    buffer: &Buffer,
    label: &str,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// Creates a shadow bind group with all shadow-related resources including CSM.
#[allow(clippy::too_many_arguments)]
pub fn create_shadow_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    shadow_texture_view: &TextureView,
    shadow_sampler: &Sampler,
    shadow_data_buffer: &Buffer,
    contact_shadow_buffer: &Buffer,
    depth_texture_view: &TextureView,
    depth_sampler: &Sampler,
    csm_atlas_view: &TextureView,
    csm_sampler: &Sampler,
    csm_uniform_buffer: &Buffer,
    label: &str,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            // Legacy single shadow map (bindings 0-1)
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(shadow_texture_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(shadow_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: shadow_data_buffer.as_entire_binding(),
            },
            // Contact shadows (bindings 3-5)
            wgpu::BindGroupEntry {
                binding: 3,
                resource: contact_shadow_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(depth_texture_view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(depth_sampler),
            },
            // CSM (bindings 6-8)
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(csm_atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::Sampler(csm_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: csm_uniform_buffer.as_entire_binding(),
            },
        ],
    })
}

/// Creates a shadow bind group without CSM (for backward compatibility).
/// Uses the legacy single shadow map only.
pub fn create_shadow_bind_group_legacy(
    device: &Device,
    layout: &BindGroupLayout,
    shadow_texture_view: &TextureView,
    shadow_sampler: &Sampler,
    shadow_data_buffer: &Buffer,
    contact_shadow_buffer: &Buffer,
    depth_texture_view: &TextureView,
    depth_sampler: &Sampler,
    // Fallback CSM resources (can be same as shadow_texture_view for placeholder)
    fallback_csm_view: &TextureView,
    fallback_csm_sampler: &Sampler,
    fallback_csm_buffer: &Buffer,
    label: &str,
) -> BindGroup {
    create_shadow_bind_group(
        device,
        layout,
        shadow_texture_view,
        shadow_sampler,
        shadow_data_buffer,
        contact_shadow_buffer,
        depth_texture_view,
        depth_sampler,
        fallback_csm_view,
        fallback_csm_sampler,
        fallback_csm_buffer,
        label,
    )
}

/// Texture views of a material. Unused slots need a fallback texture.
pub struct MaterialTextureViews<'a> {
    /// Base colour, with opacity in alpha.
    pub base_color: &'a TextureView,
    /// Roughness in green and metallic in blue.
    pub metallic_roughness: &'a TextureView,
    /// Tangent-space normal map.
    pub normal: &'a TextureView,
    /// Emitted light.
    pub emissive: &'a TextureView,
    /// Ambient occlusion in red.
    pub occlusion: &'a TextureView,
}

/// Creates a material texture bind group.
pub fn create_material_texture_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    views: &MaterialTextureViews<'_>,
    sampler: &Sampler,
    label: &str,
) -> BindGroup {
    let texture = |binding, view| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            texture(0, views.base_color),
            texture(1, views.metallic_roughness),
            texture(2, views.normal),
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            texture(4, views.emissive),
            texture(5, views.occlusion),
        ],
    })
}

/// Creates an IBL bind group for image-based lighting.
pub fn create_ibl_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    brdf_lut: &crate::brdf_lut::BrdfLut,
    irradiance_map: &crate::irradiance::IrradianceMap,
    prefilter_map: &crate::prefilter::PrefilterMap,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("IBL Bind Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&brdf_lut.view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&brdf_lut.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&irradiance_map.view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&irradiance_map.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&prefilter_map.view),
            },
        ],
    })
}

/// Resources that are shared by everything drawn in a frame (group 6).
pub struct FrameEffects<'a> {
    /// Buffer containing `FogUniform` data.
    pub fog: &'a Buffer,
    /// Screen-space ambient occlusion, or white for none.
    pub occlusion: &'a TextureView,
    /// Depth texture array with the shadow maps of point and spot lights.
    pub local_shadow_maps: &'a TextureView,
    /// Buffer containing `LocalShadowUniform` data.
    pub local_shadows: &'a Buffer,
}

/// Creates the bind group for fog and other per-frame effects.
pub fn create_fog_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    effects: &FrameEffects<'_>,
    label: &str,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: effects.fog.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(effects.occlusion),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(effects.local_shadow_maps),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: effects.local_shadows.as_entire_binding(),
            },
        ],
    })
}

/// Creates an empty bind group (for reserved/unused slots).
pub fn create_empty_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    label: &str,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[],
    })
}

/// Creates a scene storage bind group for GPU-driven indirect rendering.
pub fn create_scene_storage_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    object_data_buffer: &Buffer,
    object_metadata_buffer: &Buffer,
    material_buffer: &Buffer,
    visible_indices_buffer: &Buffer,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("PBR Indirect Scene Bind Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: object_data_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: object_metadata_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: material_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: visible_indices_buffer.as_entire_binding(),
            },
        ],
    })
}
