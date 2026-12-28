//! SSR resolve pipeline.
//!
//! Blends SSR ray tracing results with IBL fallback for a complete reflection.

use bytemuck::{Pod, Zeroable};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, Device, Queue, RenderPipeline, Sampler,
    TextureView,
};

use super::gathered::{self, Gathered};
use super::surroundings::{self, NoProbes, Surroundings};
use crate::pass::KeptBindGroups;
use crate::shader;
use crate::sky::MIRRORED_LEVELS;
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass, CountedQueue};

/// GPU-compatible parameters for SSR resolve pass.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SsrResolveParams {
    /// Inverse projection matrix, for view directions.
    pub inv_projection: [[f32; 4]; 4],
    /// Inverse view matrix, for world-space reflections.
    pub inv_view: [[f32; 4]; 4],
    /// Screen dimensions.
    pub screen_size: [f32; 2],
    /// Inverse screen dimensions (1/width, 1/height).
    pub inv_screen_size: [f32; 2],
    /// Maximum mip level for roughness-based blur.
    pub max_roughness_mip: f32,
    /// SSR enabled flag (0 = disabled, 1 = enabled).
    pub ssr_enabled: u32,
    /// Debug mode (0 = off, 1 = mask, 2 = hit_uv, 3 = hit_depth).
    pub debug_mode: u32,
    /// Not 0 where the reflections have their picture with smaller sizes
    /// ([`super::SsrSettings::cone_borders`]).
    pub cone_borders: u32,
    /// Which pixel of a block was traced. See [`super::SsrParams::traced_pixel`].
    pub traced_pixel: [u32; 2],
    /// The roughness above which the search sends no ray.
    pub roughness_limit: f32,
    /// Padding for 16-byte alignment.
    pub _padding: u32,
}

impl SsrResolveParams {
    /// Creates resolve params for the given screen size and camera.
    pub fn new(
        width: u32,
        height: u32,
        view: glam::Mat4,
        projection: glam::Mat4,
        debug_mode: u32,
    ) -> Self {
        Self {
            inv_projection: projection.inverse().to_cols_array_2d(),
            inv_view: view.inverse().to_cols_array_2d(),
            screen_size: [width as f32, height as f32],
            inv_screen_size: [1.0 / width as f32, 1.0 / height as f32],
            max_roughness_mip: (MIRRORED_LEVELS - 1) as f32,
            ssr_enabled: 1,
            debug_mode,
            cone_borders: 0,
            traced_pixel: [0, 0],
            roughness_limit: 1.0,
            _padding: 0,
        }
    }
}

/// SSR resolve render pipeline.
///
/// Blends SSR results with IBL fallback and outputs the final reflection.
pub struct SsrResolvePipeline {
    /// Render pipeline for the resolve pass.
    pub pipeline: RenderPipeline,

    /// Bind group layout for resolve parameters.
    pub params_layout: BindGroupLayout,
    /// Bind group layout for SSR results.
    pub ssr_layout: BindGroupLayout,
    /// Bind group layout for scene color.
    pub scene_layout: BindGroupLayout,
    /// Bind group layout for GBuffer.
    pub gbuffer_layout: BindGroupLayout,
    /// Bind group layout for IBL, the reflection probes and the depth.
    pub ibl_layout: BindGroupLayout,
    /// The layout of what the rays brought back, with the pyramid of depth.
    gathered_layout: BindGroupLayout,
    /// Stands in for the reflection probes in a frame without them.
    no_probes: NoProbes,

    /// Uniform buffer for resolve parameters.
    pub params_buffer: Buffer,
}

impl SsrResolvePipeline {
    /// Creates a new SSR resolve pipeline.
    pub fn new(device: &Device, output_format: wgpu::TextureFormat) -> Self {
        // Create bind group layouts
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Resolve Params Layout"),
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
        });

        let ssr_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Resolve SSR Layout"),
            entries: &[
                // Hit UV texture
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
                // Mask texture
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
                // SSR sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Resolve Scene Layout"),
            entries: &[
                // Scene color texture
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
                // Scene sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let gbuffer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Resolve GBuffer Layout"),
            entries: &[
                // Roughness texture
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
                // Normal texture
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
                // GBuffer sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let ibl_layout = surroundings::layout(device);
        let gathered_layout = gathered::read_layout(device);

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSR Resolve Pipeline Layout"),
            bind_group_layouts: &[
                Some(&params_layout),
                Some(&ssr_layout),
                Some(&scene_layout),
                Some(&gbuffer_layout),
                Some(&ibl_layout),
                Some(&gathered_layout),
            ],
            immediate_size: 0,
        });

        // Create shader module
        let source = [
            shader_file!("ssr_cone.wgsl"),
            shader_file!("ssr_resolve.wgsl"),
            shader_file!("reflection_probes.wgsl"),
        ]
        .concat();
        let shader = shader::create_shader_module(device, &source, "SSR Resolve Shader");

        // Create render pipeline
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SSR Resolve Pipeline"),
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
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // Create uniform buffer
        let params_buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("SSR Resolve Params Buffer"),
            size: std::mem::size_of::<SsrResolveParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            params_layout,
            ssr_layout,
            scene_layout,
            gbuffer_layout,
            ibl_layout,
            gathered_layout,
            no_probes: NoProbes::new(device),
            params_buffer,
        }
    }

    /// The params bind group of a pass.
    pub(crate) fn params_bind_group(&self, groups: &mut KeptBindGroups) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("SSR Resolve Params Bind Group"),
            layout: &self.params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.params_buffer.as_entire_binding(),
            }],
        })
    }

    /// The SSR results bind group of a pass.
    pub(crate) fn ssr_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        hit_uv_view: &TextureView,
        mask_view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("SSR Resolve SSR Bind Group"),
            layout: &self.ssr_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hit_uv_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// The scene color bind group of a pass.
    pub(crate) fn scene_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        scene_view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("SSR Resolve Scene Bind Group"),
            layout: &self.scene_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(scene_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// The GBuffer bind group of a pass, for resolve.
    pub(crate) fn gbuffer_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        roughness_view: &TextureView,
        normal_view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("SSR Resolve GBuffer Bind Group"),
            layout: &self.gbuffer_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(roughness_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// The group of what the surfaces mirrored where no ray hits: the sky, the reflection
    /// probes and the depth.
    pub(crate) fn ibl_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        surroundings: &Surroundings<'_>,
    ) -> BindGroup {
        surroundings::bind_group(groups, &self.ibl_layout, surroundings, &self.no_probes)
    }

    /// The group of what the rays brought back, with the pyramid of depth.
    pub(crate) fn gathered_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        gathered: &Gathered,
        depth_pyramid: &TextureView,
    ) -> BindGroup {
        gathered.read_group(groups, &self.gathered_layout, depth_pyramid)
    }

    /// Renders the SSR resolve pass.
    ///
    /// Blends SSR results with IBL fallback and outputs to the target.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &Queue,
        output_view: &TextureView,
        params: &SsrResolveParams,
        params_bind_group: &BindGroup,
        ssr_bind_group: &BindGroup,
        scene_bind_group: &BindGroup,
        gbuffer_bind_group: &BindGroup,
        (ibl_bind_group, gathered_bind_group): (&BindGroup, &BindGroup),
    ) {
        // Update params uniform
        queue.upload_buffer(&self.params_buffer, 0, bytemuck::bytes_of(params));

        // Render pass
        let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("SSR Resolve Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load, // Blend with existing content
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, params_bind_group, &[]);
        pass.set_bind_group(1, ssr_bind_group, &[]);
        pass.set_bind_group(2, scene_bind_group, &[]);
        pass.set_bind_group(3, gbuffer_bind_group, &[]);
        pass.set_bind_group(4, ibl_bind_group, &[]);
        pass.set_bind_group(5, gathered_bind_group, &[]);
        pass.draw_counted(0..3, 0..1); // Full-screen triangle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssr_resolve_params_size() {
        // Two matrices and three vec4s
        assert_eq!(std::mem::size_of::<SsrResolveParams>(), 176);
    }

    #[test]
    fn test_ssr_resolve_params_new() {
        let view = glam::Mat4::from_translation(glam::Vec3::X);
        let params = SsrResolveParams::new(1920, 1080, view, glam::Mat4::IDENTITY, 0);
        assert_eq!(params.screen_size, [1920.0, 1080.0]);
        assert_eq!(params.inv_view[3], [-1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_resolve_shader_is_valid() {
        use wgpu::naga;
        let source = [
            include_str!("../shaders/ssr_cone.wgsl"),
            include_str!("../shaders/ssr_resolve.wgsl"),
            include_str!("../shaders/reflection_probes.wgsl"),
        ]
        .concat();
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|error| panic!("{error:?}"));
    }

    // REQ-RND-008
    #[test]
    fn roughest_surfaces_use_the_last_sky_mip_level() {
        let last = (MIRRORED_LEVELS - 1) as f32;
        let params = SsrResolveParams::new(1, 1, glam::Mat4::IDENTITY, glam::Mat4::IDENTITY, 0);
        assert_eq!(params.max_roughness_mip, last);
        let constant = format!("const MAX_PREFILTER_MIP: f32 = {last:.1};");
        assert!(include_str!("../shaders/surface/shared.wgsl").contains(&constant));
    }
}
