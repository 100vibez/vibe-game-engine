//! The copy of the scene that the reflections read, with its smaller sizes (#1030).
//!
//! A ray that hits something brings back the light of a cone, not of a line: the rougher the
//! surface and the longer the ray, the wider the cone at the hit. The resolve reads the size
//! of the copy whose pixels are as wide as that cone (cone-traced screen-space reflections,
//! Uludag, *GPU Pro 5*, 2014). Without it, a rough floor mirrored a small bright lamp in a
//! few pixels that its bumps happened to aim at: sparkles that the temporal smoothing could
//! not take away.

use wgpu::{BindGroupLayout, Device, RenderPipeline, Sampler, Texture, TextureView};

use crate::pass::KeptBindGroups;
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass};
use crate::HDR_FORMAT;

/// How many sizes a copy of `width` by `height` has: down to a few pixels on its short side.
#[must_use]
pub fn level_count(width: u32, height: u32) -> u32 {
    let short = width.min(height).max(1);
    short.bit_width().saturating_sub(2).max(1)
}

/// The copy of the scene with its smaller sizes, and the pass that makes them.
pub struct SceneMips {
    texture: Texture,
    /// Every size, for the resolve.
    view: TextureView,
    /// One view for each size, to draw into and to read from.
    levels: Vec<TextureView>,
    layout: BindGroupLayout,
    pipeline: RenderPipeline,
    /// Bilinear within a size and linear between sizes.
    sampler: Sampler,
}

impl SceneMips {
    /// The copy for a picture of `width` by `height`.
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let count = level_count(width, height);
        let texture = create_texture(device, width, height, count);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let levels = (0..count)
            .map(|level| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("SSR Scene Copy Size"),
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let (layout, pipeline) = create_pipeline(device);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR Scene Copy Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            texture,
            view,
            levels,
            layout,
            pipeline,
            sampler,
        }
    }

    /// The texture whose full size the scene is copied into.
    #[must_use]
    pub fn texture(&self) -> &Texture {
        &self.texture
    }

    /// Every size of the copy.
    #[must_use]
    pub fn view(&self) -> &TextureView {
        &self.view
    }

    /// The sampler that reads between sizes.
    #[must_use]
    pub fn sampler(&self) -> &Sampler {
        &self.sampler
    }

    /// Makes the smaller sizes from the full size, which holds the scene.
    pub fn make_smaller_sizes(
        &self,
        groups: &mut KeptBindGroups,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        for pair in self.levels.windows(2) {
            let bind_group = groups.get(&wgpu::BindGroupDescriptor {
                label: Some("SSR Scene Copy Size Bind Group"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&pair[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("SSR Scene Copy Size"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &pair[1],
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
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
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw_counted(0..3, 0..1);
        }
    }
}

/// The copy of the scene for a picture of `width` by `height`, with `count` sizes.
fn create_texture(device: &Device, width: u32, height: u32, count: u32) -> Texture {
    device.make_texture(&wgpu::TextureDescriptor {
        label: Some("SSR Scene Copy"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The layout of a size that is read: its view and the sampler.
fn create_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("SSR Scene Copy Size Layout"),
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

/// The layout and the pipeline that draw a size from the one before it.
fn create_pipeline(device: &Device) -> (BindGroupLayout, RenderPipeline) {
    let layout = create_layout(device);
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("SSR Scene Copy Size Pipeline Layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let shader = shader_module!(device, "ssr_scene_mips.wgsl", "SSR Scene Copy Size Shader");
    let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("SSR Scene Copy Size Pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    (layout, pipeline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_goes_down_to_a_few_pixels_on_its_short_side() {
        assert_eq!(level_count(2560, 1440), 9);
        assert_eq!(level_count(1920, 1080), 9);
        assert_eq!(level_count(1, 1), 1);
        assert_eq!(level_count(8, 4), 1);
    }
}
