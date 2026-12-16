//! The tone mapping with local exposure: the entry point `fs_local` of the shader, with a
//! second bind group for the grid of the brightness (ADR-0125).

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, Queue, RenderPipeline, Sampler};

use crate::local_exposure::LocalExposureSettings;
use crate::pass::KeptBindGroups;
use crate::tonemapping::ToneMappingPipeline;
use crate::work::{CountedDevice, CountedQueue};

/// The part of the base that comes from the wide blur. The rest comes from the grid, which
/// keeps regions apart at their edges; the wide part keeps a small highlight brighter than
/// what is around it (ADR-0125).
const WIDE_PART: f32 = 0.15;

/// What the shader reads of the settings.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LocalParams {
    highlights_from: f32,
    contrast: f32,
    wide_part: f32,
    region_contrast: f32,
}

/// The pipeline of the tone mapping with local exposure, and what it reads besides the
/// bind group of the tone mapping.
pub(super) struct LocalToneMapping {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    sampler: Sampler,
    params: Buffer,
}

impl LocalToneMapping {
    /// The pipeline, for the bind group of `base` and one of its own.
    pub(super) fn new(
        device: &Device,
        base: &ToneMappingPipeline,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout = create_layout(device);
        let pipeline = base.pipeline_with(device, Some(&layout), "fs_local", format);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Local Exposure Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let params = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Local Exposure Settings"),
            size: std::mem::size_of::<LocalParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            layout,
            sampler,
            params,
        }
    }

    /// Writes the settings for the next frame.
    pub(super) fn write(&self, queue: &Queue, settings: LocalExposureSettings) {
        let params = LocalParams {
            highlights_from: settings.highlights_from,
            contrast: settings.highlight_contrast.clamp(0.0, 1.0),
            wide_part: WIDE_PART,
            region_contrast: settings.region_contrast.clamp(0.0, 1.0),
        };
        queue.upload_buffer(&self.params, 0, bytemuck::bytes_of(&params));
    }

    /// The second bind group, with the grid and the wide blur of this frame.
    pub(super) fn bind_group(
        &self,
        groups: &mut KeptBindGroups,
        grid: &wgpu::TextureView,
        wide: &wgpu::TextureView,
    ) -> BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Local Exposure Tone Mapping"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(grid),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(wide),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.params.as_entire_binding(),
                },
            ],
        })
    }

    /// The pipeline that draws with both bind groups.
    pub(super) fn pipeline(&self) -> &RenderPipeline {
        &self.pipeline
    }
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let types = [
        texture(wgpu::TextureViewDimension::D3),
        texture(wgpu::TextureViewDimension::D2),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Local Exposure Tone Mapping"),
        entries: &entries,
    })
}
