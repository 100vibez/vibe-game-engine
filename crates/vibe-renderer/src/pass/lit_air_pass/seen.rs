//! How far each column of the light in the air is seen (ADR-0190).

use std::borrow::Cow;

use wgpu::{BindGroupLayout, BindingResource, ComputePipeline, Device, Sampler, TextureView};

use super::super::node::{NodeContext, NodeError, PassResources};
use super::{layout_of, uniform_type, CELLS, GROUP};
use crate::shader;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// One distance for each column.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// Finds how far the air is seen, so that no light is looked for behind the surfaces.
pub(super) struct AirSeen {
    layout: BindGroupLayout,
    pipeline: ComputePipeline,
    sampler: Sampler,
    found: TextureView,
}

impl AirSeen {
    pub(super) fn new(device: &Device) -> Self {
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Air Seen"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = shader::create_shader_module(device, &source(), "Air Seen");
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("find_seen"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("find_seen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Air Seen"),
            size: wgpu::Extent3d {
                width: CELLS[0],
                height: CELLS[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            layout,
            pipeline,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Air Seen"),
                ..Default::default()
            }),
            found: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }

    /// Metres along each column to the farthest surface in it.
    pub(super) fn found(&self) -> &TextureView {
        &self.found
    }

    /// Reads the depth of the picture.
    pub(super) fn find(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        depth: &TextureView,
    ) -> Result<(), NodeError> {
        let bound = [
            resources.view()?.camera.as_entire_binding(),
            BindingResource::TextureView(depth),
            BindingResource::TextureView(&self.found),
            BindingResource::Sampler(&self.sampler),
        ];
        let entries: Vec<_> = (0..)
            .zip(bound)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Air Seen"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = ctx
            .encoder
            .start_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Air Seen"),
                timestamp_writes: None,
            });
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.dispatch_workgroups(CELLS[0].div_ceil(GROUP), CELLS[1].div_ceil(GROUP), 1);
        Ok(())
    }
}

/// Where the passes that fill the air bind the distances.
pub(super) const SEEN: u32 = 14;

/// What those passes read of them, or that all of the air is seen.
pub(super) fn seen_source(ends: bool) -> Cow<'static, str> {
    if ends {
        shader_file!("lit_air_seen.wgsl")
    } else {
        shader_file!("lit_air_all_seen.wgsl")
    }
}

/// How they bind them.
pub(super) const fn seen_type() -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

fn source() -> String {
    [
        shader_file!("lit_air_find_seen.wgsl"),
        shader_file!("lit_air_ray.wgsl"),
        shader_file!("place_of_depth.wgsl"),
    ]
    .concat()
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let types = [
        uniform_type(),
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: FORMAT,
            view_dimension: wgpu::TextureViewDimension::D2,
        },
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
    ];
    layout_of(device, "Air Seen", (0..).zip(types))
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    #[test]
    fn the_shader_is_valid() {
        let source = super::source();
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .expect("valid");
    }
}
