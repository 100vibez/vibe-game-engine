//! The GPU objects the thumbnail renderer makes once: the layouts, the sampler, the
//! pipeline and the textures it draws into.

use vibe_renderer::vertex::Vertex;

use super::MeshThumbnailRenderer;

/// The samples of each pixel, which smooth the edges of the model.
const SAMPLES: u32 = 4;

/// The format of the picture: its values are written with the sRGB curve, as a picture
/// file and the screen expect them.
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The textures that the renderer draws into.
pub(super) struct Targets {
    /// The picture, one value per pixel, which is read back.
    pub picture: wgpu::Texture,
    pub picture_view: wgpu::TextureView,
    /// The samples of the drawing, resolved into the picture.
    pub samples: wgpu::TextureView,
    /// The depth of each sample.
    pub depth: wgpu::TextureView,
}

impl Targets {
    /// The targets of a square picture of `size` pixels.
    pub fn new(device: &wgpu::Device, size: u32) -> Self {
        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        let picture_usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let picture = target_texture(
            device,
            "Mesh Thumbnail Picture",
            (size, 1),
            PICTURE_FORMAT,
            picture_usage,
        );
        let draw = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let samples = target_texture(
            device,
            "Mesh Thumbnail Samples",
            (size, SAMPLES),
            PICTURE_FORMAT,
            draw,
        );
        let depth_format = wgpu::TextureFormat::Depth32Float;
        let depth = target_texture(
            device,
            "Mesh Thumbnail Depth",
            (size, SAMPLES),
            depth_format,
            draw,
        );
        Self {
            picture_view: view(&picture),
            samples: view(&samples),
            depth: view(&depth),
            picture,
        }
    }
}

/// Creates the bind group layout of the camera and material uniforms (group 0).
pub(super) fn uniform_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Mesh Thumbnail Uniform Bind Group Layout"),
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

/// Creates the bind group layout of the texture and its sampler (group 1).
pub(super) fn texture_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Mesh Thumbnail Texture Bind Group Layout"),
        entries: &[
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
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// Creates the sampler of the material textures.
pub(super) fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Mesh Thumbnail Sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    })
}

/// Creates the bind group of a 1x1 texture that fills the texture binding of a mesh without
/// a texture. No pixel is written to it and none is read: the shader samples the texture
/// only when the uniform flag `has_texture` is set.
pub(super) fn default_texture_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let default_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Mesh Thumbnail Default Texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });

    let default_texture_view = default_texture.create_view(&wgpu::TextureViewDescriptor::default());

    // Create default texture bind group
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Mesh Thumbnail Default Texture Bind Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&default_texture_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// Creates the pipeline layout with both bind group layouts.
fn pipeline_layout(
    device: &wgpu::Device,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    texture_bind_group_layout: &wgpu::BindGroupLayout,
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Mesh Thumbnail Pipeline Layout"),
        bind_group_layouts: &[
            Some(uniform_bind_group_layout),
            Some(texture_bind_group_layout),
        ],
        immediate_size: 0,
    })
}

/// Creates the render pipeline, with both bind group layouts.
pub(super) fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    uniform_bind_group_layout: &wgpu::BindGroupLayout,
    texture_bind_group_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let pipeline_layout =
        pipeline_layout(device, uniform_bind_group_layout, texture_bind_group_layout);

    // Create render pipeline
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Mesh Thumbnail Pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            buffers: &[Some(Vertex::desc())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: PICTURE_FORMAT,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            // Both sides: a surface marked double-sided is seen from behind, and the back of
            // a closed model is behind its front.
            cull_mode: None,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: SAMPLES,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

/// Creates a square texture of `size` pixels with `samples` samples each, which the renderer
/// draws into.
fn target_texture(
    device: &wgpu::Device,
    label: &str,
    (size, samples): (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Creates the buffer the pixels of a picture are read back from.
pub(super) fn readback_buffer(device: &wgpu::Device, size: u32) -> wgpu::Buffer {
    // Buffer size needs to account for row alignment (256 bytes)
    let bytes_per_row = MeshThumbnailRenderer::aligned_bytes_per_row(size);
    let buffer_size = (bytes_per_row * size) as u64;

    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Mesh Thumbnail Readback Buffer"),
        size: buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}
