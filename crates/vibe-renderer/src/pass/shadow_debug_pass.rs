//! Shadow Debug Pass for visualizing CSM data.
//!
//! This pass renders a fullscreen view of the cascaded shadow map atlas,
//! or a screen-space cascade index view when depth and CSM uniforms are available.

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, Color, Device, LoadOp, Operations,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, Sampler, StoreOp,
    TextureFormat, TextureView,
};

use super::frame_settings::FrameSettings;
use crate::pipeline_config::DebugVisualization;
use crate::shader;

use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::work::{CountedDevice, CountedPass, CountedQueue};

/// Embedded shadow debug shader source.
pub const SHADOW_DEBUG_SHADER: &str = include_str!("../shaders/shadow_debug.wgsl");
/// Embedded shadow cascades debug shader source.
pub const SHADOW_CASCADES_DEBUG_SHADER: &str =
    include_str!("../shaders/shadow_cascades_debug.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DebugDepthParams {
    near: f32,
    far: f32,
    _padding: [f32; 2],
}

struct ShadowAtlasDebugPipeline {
    pipeline: RenderPipeline,
    bind_group_layout: BindGroupLayout,
}

impl ShadowAtlasDebugPipeline {
    fn new(device: &Device, output_format: TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow Debug Bind Group Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shadow Debug Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let shader =
            shader::create_shader_module(device, SHADOW_DEBUG_SHADER, "Shadow Debug Shader");

        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Shadow Debug Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            bind_group_layout,
        }
    }

    fn create_bind_group(&self, device: &Device, shadow_atlas: &TextureView) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow Debug Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(shadow_atlas),
            }],
        })
    }
}

struct ShadowCascadesDebugPipeline {
    pipeline: RenderPipeline,
    bind_group_layout: BindGroupLayout,
}

impl ShadowCascadesDebugPipeline {
    fn new(device: &Device, output_format: TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow Cascades Debug Bind Group Layout"),
            entries: &[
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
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
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shadow Cascades Debug Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let shader = shader::create_shader_module(
            device,
            SHADOW_CASCADES_DEBUG_SHADER,
            "Shadow Cascades Debug Shader",
        );

        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Shadow Cascades Debug Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            bind_group_layout,
        }
    }

    fn create_bind_group(
        &self,
        device: &Device,
        depth_view: &TextureView,
        depth_sampler: &Sampler,
        csm_uniform: &Buffer,
        params_buffer: &Buffer,
    ) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow Cascades Debug Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(depth_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: csm_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params_buffer.as_entire_binding(),
                },
            ],
        })
    }
}

/// Pass that visualizes CSM atlas data.
pub struct ShadowDebugPass {
    enabled: bool,
    atlas_pipeline: ShadowAtlasDebugPipeline,
    cascades_pipeline: ShadowCascadesDebugPipeline,
    depth_sampler: Sampler,
    params_buffer: Buffer,
}

impl ShadowDebugPass {
    /// Creates a new shadow debug pass.
    #[must_use]
    pub fn new(device: &Device, output_format: TextureFormat) -> Self {
        let depth_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow Cascades Debug Depth Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            compare: None,
            ..Default::default()
        });
        let params_buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Shadow Cascades Debug Params"),
            size: std::mem::size_of::<DebugDepthParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            enabled: false,
            atlas_pipeline: ShadowAtlasDebugPipeline::new(device, output_format),
            cascades_pipeline: ShadowCascadesDebugPipeline::new(device, output_format),
            depth_sampler,
            params_buffer,
        }
    }

    fn refresh_from_settings(&mut self, settings: &FrameSettings) {
        self.enabled = matches!(
            settings.config.debug.mode,
            Some(DebugVisualization::ShadowCascades | DebugVisualization::ShadowAtlas)
        );
    }
}

impl Node for ShadowDebugPass {
    fn name(&self) -> &'static str {
        "shadow_debug"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let debug_mode = resources.settings.config.debug.mode;
        if !matches!(
            debug_mode,
            Some(DebugVisualization::ShadowCascades | DebugVisualization::ShadowAtlas)
        ) {
            return Ok(());
        }

        let hdr_view = resources
            .targets
            .hdr
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr".into()))?;

        let depth_view = resources.targets.depth.as_deref();
        let (shadow_maps, csm_uniform) = {
            let outputs = resources.outputs.borrow();
            (outputs.shadow_maps.clone(), outputs.cascades.clone())
        };

        let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Shadow Debug Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        if matches!(debug_mode, Some(DebugVisualization::ShadowAtlas)) {
            let shadow_arc = match shadow_maps.clone() {
                Some(arc) => arc,
                None => {
                    log::debug!("Skipping shadow atlas debug pass: shadow atlas not available");
                    return Ok(());
                }
            };
            let shadow_view: &wgpu::TextureView = &shadow_arc;
            let bind_group = self
                .atlas_pipeline
                .create_bind_group(ctx.device, shadow_view);
            pass.set_pipeline(&self.atlas_pipeline.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw_counted(0..3, 0..1);
        } else if let (Some(depth_view), Some(csm_uniform)) = (depth_view, csm_uniform) {
            let params = DebugDepthParams {
                near: resources.camera_near,
                far: resources.camera_far,
                _padding: [0.0; 2],
            };
            ctx.queue
                .upload_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

            let bind_group = self.cascades_pipeline.create_bind_group(
                ctx.device,
                depth_view,
                &self.depth_sampler,
                csm_uniform.as_ref(),
                &self.params_buffer,
            );
            pass.set_pipeline(&self.cascades_pipeline.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw_counted(0..3, 0..1);
        } else {
            let shadow_arc = match shadow_maps.clone() {
                Some(arc) => arc,
                None => {
                    log::debug!("Skipping shadow debug pass: shadow atlas not available");
                    return Ok(());
                }
            };
            let shadow_view: &wgpu::TextureView = &shadow_arc;
            let bind_group = self
                .atlas_pipeline
                .create_bind_group(ctx.device, shadow_view);
            pass.set_pipeline(&self.atlas_pipeline.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw_counted(0..3, 0..1);
        }

        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &FrameSettings) {
        self.refresh_from_settings(settings);
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}
