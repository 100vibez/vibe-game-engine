//! Draws objects into shadow maps.

use glam::Mat4;
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, RenderPass, RenderPipeline, TextureFormat};

use crate::objects::{create_objects_layout, DrawList, ObjectTable, SurfaceKind};
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::texture_utils::DefaultTextures;
use crate::work::CountedDevice;
use crate::{shader, vertex::Vertex};

pub use crate::shader::SHADOW_SHADER;

/// Depth texture format used for shadow maps.
pub const SHADOW_DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Size of the buffer of a light: its view and projection.
pub(crate) const LIGHT_SIZE: usize = std::mem::size_of::<[[f32; 4]; 4]>();

/// The contents of the buffer of a light with this view and projection.
#[must_use]
pub(crate) fn light_bytes(view_proj: &Mat4) -> [u8; LIGHT_SIZE] {
    bytemuck::cast(view_proj.to_cols_array_2d())
}

/// Pipelines that write only the depth of what a light sees.
///
/// Triangles are drawn from both sides, because many models are not closed.
pub struct ShadowPipeline {
    solid: RenderPipeline,
    /// Cuts the holes of materials with an alpha cutoff.
    masked: RenderPipeline,
    light_layout: BindGroupLayout,
    material_layout: BindGroupLayout,
}

impl ShadowPipeline {
    /// Creates the pipelines.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow Light Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let objects_layout = create_objects_layout(device);
        let material_layout =
            create_material_texture_bind_group_layout(device, "Shadow Material Layout");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shadow Pipeline Layout"),
            bind_group_layouts: &[
                Some(&light_layout),
                Some(&objects_layout),
                Some(&material_layout),
            ],
            immediate_size: 0,
        });
        let module = shader::create_shader_module(device, SHADOW_SHADER, "Shadow Shader");
        let create = |masked: bool| {
            device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Shadow Pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(if masked { "vs_masked" } else { "vs_main" }),
                    buffers: &[Some(Vertex::desc())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                // Without a fragment shader, only the depth is written.
                fragment: masked.then(|| wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_masked"),
                    targets: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: SHADOW_DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    // The shader that reads the map keeps surfaces from shadowing
                    // themselves.
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            solid: create(false),
            masked: create(true),
            light_layout,
            material_layout,
        }
    }

    /// Creates the bind group of a light from a uniform buffer with its view and projection,
    /// a matrix of 4 columns.
    #[must_use]
    pub fn create_light(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow Light"),
            layout: &self.light_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    /// Creates the textures for materials that have none.
    #[must_use]
    pub fn create_untextured(&self, device: &Device, textures: &DefaultTextures) -> BindGroup {
        create_material_texture_bind_group(
            device,
            &self.material_layout,
            &textures.material_views(),
            &textures.sampler,
            "Shadow Default Material",
        )
    }

    /// Draws a list into the shadow map of a pass.
    pub fn draw(
        &self,
        pass: &mut RenderPass<'_>,
        table: &ObjectTable,
        list: &DrawList,
        light: &BindGroup,
        untextured: &BindGroup,
    ) {
        pass.set_bind_group(0, light, &[]);
        table.draw(pass, list, 1, Some((2, untextured)), |object| {
            if object.kind == SurfaceKind::Masked {
                &self.masked
            } else {
                &self.solid
            }
        });
    }
}
