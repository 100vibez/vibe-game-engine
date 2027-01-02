//! Filters a drawn probe for the roughness of mirrors, with the filters of the sky maps
//! (`cube_filter.wgsl`): its levels are halved down to one texel, and each level of the probe's
//! cube is filtered with GGX from them (Karis 2013).

use wgpu::{BindGroup, BindGroupLayout, Buffer, CommandEncoder, Device, Queue, RenderPipeline};

use super::maps::{face, level, ProbeMaps};
use super::shrink::Shrink;
use super::PROBE_LEVELS;
use crate::pass::KeptBindGroups;
use crate::sky::{draw_into, MapParams, MAP_FORMAT};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedQueue};

/// The pipelines and the numbers of the filters.
pub(crate) struct Filter {
    layout: BindGroupLayout,
    half: RenderPipeline,
    mirrored: RenderPipeline,
    params: Buffer,
    sampler: wgpu::Sampler,
    shrink: Shrink,
    /// The bindings for the maps they were made for: each level read for the next, and the
    /// whole cube read for the filter.
    groups: Option<(Vec<BindGroup>, BindGroup)>,
}

impl Filter {
    pub fn new(device: &Device) -> Self {
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Reflection Probe Filter"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = shader_module!(device, "cube_filter.wgsl", "Reflection Probe Filter");
        let pipeline =
            |entry_point| filter_pipeline(device, (&pipeline_layout, &module), entry_point);
        let params = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Reflection Probe Filter"),
            size: std::mem::size_of::<MapParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Reflection Probe Filter"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            half: pipeline("fs_half"),
            mirrored: pipeline("fs_mirrored"),
            layout,
            params,
            sampler,
            shrink: Shrink::new(device),
            groups: None,
        }
    }

    /// The maps are new, with `size` texels a side: the bindings are made again for them.
    pub fn take(&mut self, queue: &Queue, size: u32) {
        let numbers = MapParams::filter(size);
        queue.upload_buffer(&self.params, 0, bytemuck::bytes_of(&numbers));
        self.groups = None;
        self.shrink.forget();
    }

    /// Makes the side `side` of the drawn cube, when it was drawn at twice its size.
    pub fn finish_side(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        (maps, side): (&ProbeMaps, usize),
    ) {
        if let Some(large) = &maps.large {
            self.shrink.run(device, encoder, (large, &maps.sides[side]));
        }
    }

    /// Draws the sky behind a side `side` of the drawn cube, into `target`: `sky` with its
    /// sampler, or black for a frame without a sky.
    pub fn draw_sky(
        &self,
        groups: &mut KeptBindGroups,
        encoder: &mut CommandEncoder,
        sky: Option<(&wgpu::TextureView, &wgpu::Sampler)>,
        (target, side): (&wgpu::TextureView, u32),
    ) {
        let Some((sky, sampler)) = sky else {
            encoder.start_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Reflection Probe Without Sky"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            return;
        };
        let group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Reflection Probe Sky"),
            layout: &self.layout,
            entries: &entries(&self.params, sky, sampler),
        });
        draw_into(encoder, &self.half, target, &group, side..side + 1);
    }

    /// Halves the drawn cube level by level, and filters it into the cube `cube` of the array.
    pub fn run(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        maps: &ProbeMaps,
        cube: u32,
    ) {
        let (halves, whole) = self.groups.get_or_insert_with(|| {
            let group = |view: &wgpu::TextureView| {
                bind_group(device, &self.layout, (&self.params, view, &self.sampler))
            };
            let halves = (1..maps.drawn.mip_level_count())
                .map(|below| group(&level(&maps.drawn, below - 1)))
                .collect();
            (halves, group(&maps.drawn_view))
        });
        for (target, group) in (1..).zip(halves.iter()) {
            for side in 0..6 {
                let view = face(&maps.drawn, side, target);
                draw_into(encoder, &self.half, &view, group, side..side + 1);
            }
        }
        for target in 0..PROBE_LEVELS {
            for side in 0..6 {
                let view = face(&maps.array, cube * 6 + side, target);
                let slot = target * 6 + side;
                draw_into(encoder, &self.mirrored, &view, whole, slot..slot + 1);
            }
        }
    }
}

/// The pipeline of the fragment shader `entry_point` of `cube_filter.wgsl`.
pub(super) fn filter_pipeline(
    device: &Device,
    (layout, module): (&wgpu::PipelineLayout, &wgpu::ShaderModule),
    entry_point: &str,
) -> RenderPipeline {
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry_point),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry_point),
            targets: &[Some(MAP_FORMAT.into())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// The numbers (0), a cube (2) and its sampler (3), as `cube_filter.wgsl` reads them.
fn create_layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let cube = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::Cube,
        multisampled: false,
    };
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Reflection Probe Filter"),
        entries: &[entry(0, uniform), entry(2, cube), entry(3, sampler)],
    })
}

fn bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    (params, cube, sampler): (&Buffer, &wgpu::TextureView, &wgpu::Sampler),
) -> BindGroup {
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Reflection Probe Filter"),
        layout,
        entries: &entries(params, cube, sampler),
    })
}

/// The bindings of a filter that reads `cube`.
fn entries<'a>(
    params: &'a Buffer,
    cube: &'a wgpu::TextureView,
    sampler: &'a wgpu::Sampler,
) -> [wgpu::BindGroupEntry<'a>; 3] {
    [
        wgpu::BindGroupEntry {
            binding: 0,
            resource: params.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::TextureView(cube),
        },
        wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Sampler(sampler),
        },
    ]
}
