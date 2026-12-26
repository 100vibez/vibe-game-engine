//! Attachments and pipelines used by the half-size picture and its lookup.
use crate::vertex::Vertex;
use crate::work::CountedDevice;
use crate::HDR_FORMAT;
use wgpu::{
    BindGroupLayout, CompareFunction, DepthStencilState, Device, Extent3d, FragmentState,
    PipelineCompilationOptions, RenderPipeline, RenderPipelineDescriptor, ShaderModule,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, VertexState,
};

pub(super) fn target(device: &Device, size: [u32; 2], format: TextureFormat) -> TextureView {
    device
        .make_texture(&TextureDescriptor {
            label: Some("Level water capture"),
            size: Extent3d {
                width: size[0].div_ceil(2),
                height: size[1].div_ceil(2),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            texture_binding_view_dimension: None,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

pub(super) struct Surface {
    pub pipe: RenderPipeline,
    pub layout: BindGroupLayout,
}

impl Surface {
    pub fn lookup(device: &Device, depth: TextureFormat, (air, lit_air): (bool, bool)) -> Self {
        let mut parts = vec![
            shader_file!("level_water.wgsl"),
            shader_file!("fog.wgsl"),
            shader_file!("air_light.wgsl"),
        ];
        if air {
            parts.extend([
                shader_file!("air_range.wgsl"),
                shader_file!("air_lookup.wgsl"),
                shader_file!("level_water_air.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("surface/air_none.wgsl"));
        }
        if lit_air {
            parts.extend([
                shader_file!("level_water_lit_air.wgsl"),
                shader_file!("lit_air_lookup.wgsl"),
                shader_file!("lit_air_places.wgsl"),
            ]);
        } else {
            parts.push(shader_file!("level_water_no_lit_air.wgsl"));
        }
        let module = crate::shader::create_shader_module(device, &parts.concat(), "Level water");
        Self::new(device, &module, Some(depth))
    }

    pub fn sky(device: &Device) -> Self {
        let source = [
            shader_file!("sky_table.wgsl"),
            shader_file!("fog.wgsl"),
            shader_file!("sun_disc.wgsl"),
            shader_file!("skybox.wgsl"),
            shader_file!("level_water_sky.wgsl"),
            shader_file!("lit_air_none.wgsl"),
        ]
        .concat();
        let module = crate::shader::create_shader_module(device, &source, "Level water sky");
        Self::new(device, &module, None)
    }
    pub fn new(device: &Device, module: &ShaderModule, depth: Option<TextureFormat>) -> Self {
        let water = depth.is_some();
        let guard = [("guard_band", f64::from(super::pass::GUARD))];
        let geometry = [Some(Vertex::desc())];
        let pipe = device.make_render_pipeline(&RenderPipelineDescriptor {
            label: Some(if water {
                "Level water lookup"
            } else {
                "Level water sky"
            }),
            layout: None,
            vertex: VertexState {
                module,
                entry_point: Some(if water { "water_vertex" } else { "vs_main" }),
                buffers: if water { &geometry } else { &[] },
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module,
                entry_point: Some(if water { "water_pixel" } else { "sky_pixel" }),
                targets: &[Some(HDR_FORMAT.into())],
                compilation_options: PipelineCompilationOptions {
                    constants: if water { &[] } else { &guard },
                    ..Default::default()
                },
            }),
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: depth.unwrap_or(TextureFormat::Depth32Float),
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: if water { -2 } else { 0 },
                    ..Default::default()
                },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            layout: pipe.get_bind_group_layout(0),
            pipe,
        }
    }
}
