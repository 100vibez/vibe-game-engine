//! The pipelines of the sprites, and what they bind.

use wgpu::{BindGroupLayout, Device, RenderPipeline, ShaderModule, ShaderStages};

use super::shifts::SHIFT_SIZE;
use super::SpriteSettings;
use crate::pass::lit_air_pass::lit_air_entries;
use crate::pass::opaque_pass::HDR_FORMAT;
use crate::pass::MOTION_VECTORS_FORMAT;
use crate::sprite::{picture_layout, ROW_LAYOUT};
use crate::work::CountedDevice;

/// The layout of group 0: the views, the fog, and the shift of a run, which each draw call
/// chooses by its offset.
pub(super) fn frame_layout(device: &Device, lit_air: bool) -> BindGroupLayout {
    let uniform =
        |binding, visibility, size: Option<wgpu::BufferSize>| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: size.is_some(),
                min_binding_size: size,
            },
            count: None,
        };
    let mut entries = vec![
        uniform(0, ShaderStages::VERTEX_FRAGMENT, None),
        uniform(1, ShaderStages::FRAGMENT, None),
        uniform(2, ShaderStages::VERTEX, wgpu::BufferSize::new(SHIFT_SIZE)),
        wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ];
    if lit_air {
        entries.extend(lit_air_entries(5));
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Sprites"),
        entries: &entries,
    })
}

/// A cube map of one black texel per side, and a sampler for it: no light of a sky.
pub(super) fn no_sky(device: &Device) -> (wgpu::TextureView, wgpu::Sampler) {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("No Sky For Sprites"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::Cube),
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("No Sky For Sprites"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    (view, sampler)
}

/// The pipelines that draw the rows of one layout.
pub(super) struct Pipelines {
    /// The light, and the motion with it when there is no lens.
    pub light: RenderPipeline,
    /// The motion, for a camera with a lens in a frame that mixes pictures over time. A thin
    /// veil leaves the motion of what is behind it, and the target of the motion cannot blend,
    /// so the light and the motion of a sprite do not cover the same pixels.
    pub motion: Option<RenderPipeline>,
}

impl Pipelines {
    pub(super) fn new(
        device: &Device,
        settings: SpriteSettings,
        shader: (&BindGroupLayout, &ShaderModule),
        before: wgpu::VertexBufferLayout<'static>,
    ) -> Self {
        let make = |entries| pipeline(device, settings, shader, before.clone(), entries);
        let light = match (settings.lens, settings.draws_motion) {
            (false, false) => ("vs_sprite", "fs_sprite"),
            (false, true) => ("vs_moving", "fs_moving"),
            (true, _) => ("vs_lens", "fs_lens"),
        };
        let moves = settings.lens && settings.draws_motion;
        Self {
            light: make(light),
            motion: moves.then(|| make(("vs_lens_moving", "fs_lens_moving"))),
        }
    }
}

/// The pipeline, which reads the places of the frame before from `before` if the frame has
/// motion vectors.
fn pipeline(
    device: &Device,
    settings: SpriteSettings,
    (frame_layout, module): (&BindGroupLayout, &ShaderModule),
    before: wgpu::VertexBufferLayout<'static>,
    entries: (&'static str, &'static str),
) -> RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Sprites"),
        bind_group_layouts: &[Some(frame_layout), Some(&picture_layout(device))],
        immediate_size: 0,
    });
    let light = wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    };
    let (vertex, fragment) = entries;
    let mut targets = [Some(light), Some(MOTION_VECTORS_FORMAT.into())];
    // A draw of the light alone, or of the motion alone, leaves the other target as it is.
    let left_alone = match fragment {
        "fs_lens" => Some(1),
        "fs_lens_moving" => Some(0),
        _ => None,
    };
    if let Some(target) = left_alone.and_then(|target| targets[target].as_mut()) {
        target.blend = None;
        target.write_mask = wgpu::ColorWrites::empty();
    }
    let written = 1 + usize::from(settings.draws_motion);
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Sprites"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            buffers: &[Some(ROW_LAYOUT), Some(before)][..written],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &targets[..written],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        // Seen from both sides.
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: settings.depth_format,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
