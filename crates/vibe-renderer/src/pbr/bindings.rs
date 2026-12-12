//! Bind group layouts and bind group creation for PBR pipelines.
//!
//! This module provides functions for creating bind group layouts and bind groups
//! used in both forward and indirect PBR rendering pipelines.

use super::SurfaceShader;
use crate::gi::ProbeResources;
use crate::pass::{KeptBindGroups, LightBuffers};
use crate::work::CountedDevice;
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

/// Creates the layout of group 3: the shadows of the sun and contact shadows, for the
/// versions that `shader` contains (`SurfaceShader::shadow_entries`).
pub fn create_shadow_bind_group_layout(
    device: &Device,
    label: &str,
    shader: SurfaceShader,
) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &shader.shadow_entries(),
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

/// Creates the layout of group 6: fog, and ambient occlusion, the shadows of lamps and the
/// probes for the versions that `shader` contains (`SurfaceShader::effect_entries`).
pub fn create_fog_bind_group_layout(
    device: &Device,
    label: &str,
    shader: SurfaceShader,
) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &shader.effect_entries(),
    })
}

// ============================================================================
// Bind Group Creation Functions
// ============================================================================

/// The camera bind group of a pass.
pub(crate) fn camera_bind_group(
    groups: &mut KeptBindGroups,
    layout: &BindGroupLayout,
    buffer: &Buffer,
    label: &str,
) -> BindGroup {
    groups.get(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// The bind group of a pass for the light of the scene (group 1).
pub(crate) fn lighting_bind_group(
    groups: &mut KeptBindGroups,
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
    groups.get(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            entry(0, &light.lighting),
            entry(1, &light.lamps),
            entry(2, &light.lists),
        ],
    })
}

/// What the chosen versions give group 3. A version that is not chosen gives nothing.
#[derive(Default)]
pub(crate) struct ShadowInputs<'a> {
    /// Contact shadows: their settings and the depth pyramid.
    pub contact: Option<(&'a Buffer, &'a TextureView)>,
    /// The sun: its shadow maps (one layer for each cascade), their comparison sampler and
    /// the cascades.
    pub sun: Option<(&'a TextureView, &'a Sampler, &'a Buffer)>,
}

/// The bind group of a pass for group 3.
pub(crate) fn shadow_bind_group(
    groups: &mut KeptBindGroups,
    layout: &BindGroupLayout,
    inputs: &ShadowInputs<'_>,
    label: &str,
) -> BindGroup {
    use wgpu::BindingResource::{Sampler, TextureView};
    let mut resources = Vec::new();
    if let Some((settings, depth)) = inputs.contact {
        resources.extend([(3, settings.as_entire_binding()), (4, TextureView(depth))]);
    }
    if let Some((maps, sampler, cascades)) = inputs.sun {
        resources.extend([
            (6, TextureView(maps)),
            (7, Sampler(sampler)),
            (8, cascades.as_entire_binding()),
        ]);
    }
    let entries: Vec<_> = resources
        .into_iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    groups.get(&wgpu::BindGroupDescriptor {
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
    device.make_bind_group(&wgpu::BindGroupDescriptor {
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
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Light of the Sky"),
        layout,
        entries: &entries,
    })
}

/// What group 6 holds for everything drawn in a frame: fog, and what the chosen versions
/// give. A version that is not chosen gives nothing.
pub(crate) struct FrameEffects<'a> {
    pub fog: &'a Buffer,
    /// Ambient occlusion measured on the picture.
    pub occlusion: Option<&'a TextureView>,
    /// The shadows of lamps: their maps, the matrices (`LocalShadowUniform`) and a
    /// comparison sampler.
    pub lamp_shadows: Option<(&'a TextureView, &'a Buffer, &'a Sampler)>,
    /// The probes of indirect light, and the sampler of their pictures.
    pub probes: Option<(&'a ProbeResources, &'a Sampler)>,
}

/// The bind group of a pass for group 6.
pub(crate) fn fog_bind_group(
    groups: &mut KeptBindGroups,
    layout: &BindGroupLayout,
    effects: &FrameEffects<'_>,
    label: &str,
) -> BindGroup {
    use wgpu::BindingResource::{Sampler, TextureView};
    let mut resources = vec![(0, effects.fog.as_entire_binding())];
    if let Some(occlusion) = effects.occlusion {
        resources.push((1, TextureView(occlusion)));
    }
    if let Some((maps, matrices, sampler)) = effects.lamp_shadows {
        resources.extend([
            (2, TextureView(maps)),
            (3, matrices.as_entire_binding()),
            (9, Sampler(sampler)),
        ]);
    }
    if let Some((probes, sampler)) = effects.probes {
        resources.extend([
            (4, probes.grid.as_entire_binding()),
            (5, probes.states.as_entire_binding()),
            (6, TextureView(&probes.light)),
            (7, TextureView(&probes.depth)),
            (8, Sampler(sampler)),
        ]);
    }
    let entries: Vec<_> = resources
        .into_iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    groups.get(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}
