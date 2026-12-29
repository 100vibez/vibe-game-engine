//! Draws objects into shadow maps.

use glam::Mat4;
use wgpu::{
    BindGroup, BindGroupLayout, Device, Features, Queue, RenderPass, RenderPipeline, TextureFormat,
};

use crate::objects::{create_objects_layout, DrawList, ObjectTable, SurfaceKind};
use crate::pass::KeptUniform;
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::texture_utils::DefaultTextures;
use crate::work::CountedDevice;
use crate::{shader, vertex::Vertex};

pub use crate::shader::SHADOW_SHADER;

/// Depth texture format used for shadow maps.
pub const SHADOW_DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// The view and projection with which a shadow map is drawn, in a buffer that is kept.
pub(crate) struct ShadowLight {
    view_proj: KeptUniform,
    group: BindGroup,
}

impl ShadowLight {
    /// Sets the view and projection. Once per frame, as a [`KeptUniform`] needs.
    pub(crate) fn write(&mut self, queue: &Queue, view_proj: &Mat4) -> &BindGroup {
        let columns = view_proj.to_cols_array_2d();
        self.view_proj.write(queue, bytemuck::bytes_of(&columns));
        &self.group
    }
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
    /// The layout of the group with the view and projection of the light.
    pub(crate) fn light_layout(&self) -> &BindGroupLayout {
        &self.light_layout
    }

    /// Creates the pipelines.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        Self::with_depth(device, false)
    }

    /// Creates the pipelines for a light without a place, such as the sun. What is in front
    /// of the depth that the map covers throws its shadow too, as if it was where the depth
    /// begins. A GPU without [`wgpu::Features::DEPTH_CLIP_CONTROL`] cuts it off.
    pub(crate) fn for_sun(device: &Device) -> Self {
        let features = device.features();
        Self::with_depth(device, features.contains(Features::DEPTH_CLIP_CONTROL))
    }

    fn with_depth(device: &Device, unclipped_depth: bool) -> Self {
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
        let module =
            shader::create_material_shader(device, &shader_file!("shadow.wgsl"), "Shadow Shader");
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
                    unclipped_depth,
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

    /// Creates the buffer and the bind group of a shadow map.
    #[must_use]
    pub(crate) fn create_light(&self, device: &Device, label: &str) -> ShadowLight {
        let view_proj = KeptUniform::new(device, label, std::mem::size_of::<[[f32; 4]; 4]>());
        let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.light_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_proj.buffer().as_entire_binding(),
            }],
        });
        ShadowLight { view_proj, group }
    }

    /// Creates the textures for materials that have none.
    #[must_use]
    pub fn create_untextured(&self, device: &Device, textures: &DefaultTextures) -> BindGroup {
        create_material_texture_bind_group(
            device,
            &self.material_layout,
            &textures.material_views(),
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
