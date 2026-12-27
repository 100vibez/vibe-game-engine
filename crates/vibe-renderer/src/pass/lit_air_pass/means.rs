//! The light from all sides of each probe, for the air (ADR-0190).

use std::sync::{Arc, Mutex};

use wgpu::{BindGroupLayout, BindingResource, ComputePipeline, Device, Sampler, TextureView};

use super::super::node::NodeContext;
use super::{layout_of, FORMAT, GROUP};
use crate::shader;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// Pixels of a probe in the picture of their light. NOTE: must match `probe_common.wgsl`.
const PROBE: u32 = 8;

/// Finds one mean for each probe, once in a frame.
pub(super) struct ProbeMeans {
    layout: BindGroupLayout,
    pipeline: ComputePipeline,
    /// The means, for a picture of the light with so many probes and layers.
    found: Mutex<Option<([u32; 3], Arc<TextureView>)>>,
}

impl ProbeMeans {
    pub(super) fn new(device: &Device) -> Self {
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Probe Means"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = shader::create_shader_module(device, &source(), "Probe Means");
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fill_means"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("fill_means"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            layout,
            pipeline,
            found: Mutex::new(None),
        }
    }

    fn target(&self, device: &Device, size: [u32; 3]) -> Arc<TextureView> {
        let mut found = self.found.lock().expect("probe means lock poisoned");
        if let Some((_, view)) = found.as_ref().filter(|(made_for, _)| *made_for == size) {
            return Arc::clone(view);
        }
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Probe Means"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: size[2],
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        }));
        *found = Some((size, Arc::clone(&view)));
        view
    }

    /// The means of the probes in the picture `light`, a layer for each of its layers.
    pub(super) fn find(
        &self,
        ctx: &mut NodeContext<'_>,
        light: &TextureView,
        sampler: &Sampler,
    ) -> Arc<TextureView> {
        let picture = light.texture();
        let size = [
            picture.width() / PROBE,
            picture.height() / PROBE,
            picture.depth_or_array_layers(),
        ];
        let means = self.target(ctx.device, size);
        let entry = |(binding, resource)| wgpu::BindGroupEntry { binding, resource };
        let entries = [
            (0, BindingResource::TextureView(&means)),
            (5, BindingResource::TextureView(light)),
            (7, BindingResource::Sampler(sampler)),
        ]
        .map(entry);
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Probe Means"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = ctx
            .encoder
            .start_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Probe Means"),
                timestamp_writes: None,
            });
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.dispatch_workgroups(size[0].div_ceil(GROUP), size[1].div_ceil(GROUP), size[2]);
        drop(pass);
        means
    }
}

fn source() -> String {
    [
        shader_file!("lit_air_probe_means.wgsl"),
        shader_file!("probes.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("probe_volume_list.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let layers = wgpu::TextureViewDimension::D2Array;
    let types = [
        (
            0,
            wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: FORMAT,
                view_dimension: layers,
            },
        ),
        (
            5,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: layers,
                multisampled: false,
            },
        ),
        (
            7,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
    ];
    layout_of(device, "Probe Means", types)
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
