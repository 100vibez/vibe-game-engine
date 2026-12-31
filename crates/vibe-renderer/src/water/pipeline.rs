//! Attachments of the half-size picture, and the pipeline that draws the sky into it.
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
    /// With the disc of the sun, or without it for water that finds its glare by itself.
    pub fn sky(device: &Device, shows_sun: bool) -> Self {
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
        Self::new(device, &module, shows_sun)
    }

    fn new(device: &Device, module: &ShaderModule, shows_sun: bool) -> Self {
        let guard = [
            ("guard_band", f64::from(super::mirror::GUARD)),
            ("shows_sun", f64::from(u8::from(shows_sun))),
        ];
        let pipe = device.make_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Level water sky"),
            layout: None,
            vertex: VertexState {
                module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module,
                entry_point: Some("sky_pixel"),
                targets: &[Some(HDR_FORMAT.into())],
                compilation_options: PipelineCompilationOptions {
                    constants: &guard,
                    ..Default::default()
                },
            }),
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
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
