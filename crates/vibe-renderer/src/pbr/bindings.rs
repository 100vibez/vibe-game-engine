//! Bind group layouts and bind group creation for PBR pipelines.
//!
//! This module provides functions for creating bind group layouts and bind groups
//! used in both forward and indirect PBR rendering pipelines.

use crate::gi::ProbeResources;
use crate::pass::LightBuffers;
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

/// Creates the layout for the light of the scene (group 1).
///
/// - Binding 0: ambient and directional light, and how the lists are ordered
/// - Binding 1: lamps
/// - Binding 2: lists of the lamps in each block of the view
pub fn create_lighting_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    let storage = wgpu::BufferBindingType::Storage { read_only: true };
    let entries = [
        (0, wgpu::BufferBindingType::Uniform),
        (1, storage),
        (2, storage),
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries.map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }),
    })
}

/// Creates a shadow bind group layout for PBR rendering.
///
/// Layout: Group 3
/// - Binding 3: Contact shadow uniform
/// - Binding 4: Depth texture for contact shadow ray marching (R32Float)
/// - Binding 5: Depth sampler for contact shadows
/// - Binding 6: Shadow maps of the sun, one layer for each cascade
/// - Binding 7: Comparison sampler for shadow maps
/// - Binding 8: Cascades of the sun
pub fn create_shadow_bind_group_layout(device: &Device, label: &str) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[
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
            // binding 6: shadow maps of the sun (texture_depth_2d_array)
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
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

const PROBE_PICTURE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};

fn buffer_type(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn probe_entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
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
            probe_entry(4, buffer_type(wgpu::BufferBindingType::Uniform)),
            probe_entry(
                5,
                buffer_type(wgpu::BufferBindingType::Storage { read_only: true }),
            ),
            probe_entry(6, PROBE_PICTURE),
            probe_entry(7, PROBE_PICTURE),
            probe_entry(
                8,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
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

/// Creates the bind group for the light of the scene (group 1).
pub fn create_lighting_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    light: &LightBuffers,
    label: &str,
) -> BindGroup {
    fn entry(binding: u32, buffer: &Buffer) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        }
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            entry(0, &light.lighting),
            entry(1, &light.lamps),
            entry(2, &light.lists),
        ],
    })
}

/// What a shader needs for the shadows of the sun.
pub struct ShadowInputs<'a> {
    pub contact_shadows: &'a Buffer,
    /// Depth of the picture, for contact shadows.
    pub depth: &'a TextureView,
    pub depth_sampler: &'a Sampler,
    /// Shadow maps, one layer for each cascade.
    pub maps: &'a TextureView,
    pub map_sampler: &'a Sampler,
    pub cascades: &'a Buffer,
}

/// Creates a shadow bind group.
pub fn create_shadow_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    inputs: &ShadowInputs<'_>,
    label: &str,
) -> BindGroup {
    use wgpu::BindingResource::{Sampler, TextureView};
    let resources = [
        inputs.contact_shadows.as_entire_binding(),
        TextureView(inputs.depth),
        Sampler(inputs.depth_sampler),
        TextureView(inputs.maps),
        Sampler(inputs.map_sampler),
        inputs.cascades.as_entire_binding(),
    ];
    let entries: Vec<_> = (3..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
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

/// Creates the bind group for the light of the sky (group 5).
pub fn create_ibl_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    brdf: &crate::brdf_lut::BrdfLut,
    matt: &TextureView,
    mirrored: &TextureView,
    sampler: &Sampler,
) -> BindGroup {
    use wgpu::BindingResource::{Sampler, TextureView};
    let resources = [
        TextureView(&brdf.view),
        Sampler(&brdf.sampler),
        TextureView(matt),
        Sampler(sampler),
        TextureView(mirrored),
    ];
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Light of the Sky"),
        layout,
        entries: &entries,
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
    /// Indirect light, or none.
    pub probes: &'a ProbeResources,
    pub probe_sampler: &'a Sampler,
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
            wgpu::BindGroupEntry {
                binding: 4,
                resource: effects.probes.grid.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: effects.probes.states.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&effects.probes.light),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(&effects.probes.depth),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::Sampler(effects.probe_sampler),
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
