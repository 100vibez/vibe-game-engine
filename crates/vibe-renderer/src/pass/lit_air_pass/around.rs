//! The light around the air, from the probes of the scene (ADR-0190).

use wgpu::{BindGroupLayout, BindingResource, ComputePipeline, Device, Sampler, TextureView};

use super::super::node::{NodeContext, NodeError, PassResources};
use super::means::ProbeMeans;
use super::seen::{seen_source, seen_type, SEEN};
use super::{layout_of, uniform_type, CELLS, FORMAT, GROUP};
use crate::shader;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// Finds the light around the air for the pass that fills the light in it.
pub(super) struct AirAround {
    layout: BindGroupLayout,
    pipeline: ComputePipeline,
    means: ProbeMeans,
    found: TextureView,
}

impl AirAround {
    /// `ends`: the air is filled only as far as it is seen.
    pub(super) fn new(device: &Device, ends: bool) -> Self {
        let layout = create_layout(device, ends);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Light Around The Air"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = shader::create_shader_module(device, &source(ends), "Light Around The Air");
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fill_around"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("fill_around"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let [width, height, depth_or_array_layers] = CELLS;
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Light Around The Air"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            layout,
            pipeline,
            means: ProbeMeans::new(device),
            found: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }

    /// What the light around the air has more than that of the open sky.
    pub(super) fn found(&self) -> &TextureView {
        &self.found
    }

    /// Reads the probes for the view of the frame. `places` is the `LitAirUniform`, and `seen` how
    /// far each column is seen.
    pub(super) fn fill(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        places: &wgpu::Buffer,
        sampler: &Sampler,
        seen: Option<&TextureView>,
    ) -> Result<(), NodeError> {
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let outputs = resources.outputs.borrow();
        let probes = outputs.probes.as_ref().ok_or_else(|| missing("probes"))?;
        let sky = resources.sky_matt.as_deref();
        let sky = sky.ok_or_else(|| missing("sky_matt"))?;
        let means = self.means.find(ctx, &probes.light, sampler);
        let bound = [
            resources.view()?.camera.as_entire_binding(),
            places.as_entire_binding(),
            BindingResource::TextureView(&self.found),
            probes.grid.as_entire_binding(),
            probes.states.as_entire_binding(),
            BindingResource::TextureView(&probes.light),
            BindingResource::TextureView(&probes.depth),
            BindingResource::Sampler(sampler),
            probes.volumes.as_entire_binding(),
            BindingResource::TextureView(sky),
            BindingResource::TextureView(&means),
        ];
        let seen = seen.map(|seen| (SEEN, BindingResource::TextureView(seen)));
        let entries: Vec<_> = (0..)
            .zip(bound)
            .chain(seen)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Light Around The Air"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = ctx
            .encoder
            .start_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Light Around The Air"),
                timestamp_writes: None,
            });
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.dispatch_workgroups(CELLS[0].div_ceil(GROUP), CELLS[1].div_ceil(GROUP), 1);
        Ok(())
    }
}

fn source(ends: bool) -> String {
    [
        seen_source(ends),
        shader_file!("lit_air_probes.wgsl"),
        shader_file!("lit_air_places.wgsl"),
        shader_file!("lit_air_ray.wgsl"),
        shader_file!("place_of_depth.wgsl"),
        shader_file!("lit_air_surfaces.wgsl"),
        shader_file!("probes_volumes.wgsl"),
        shader_file!("probes_surfaces.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("probe_volume_list.wgsl"),
        shader_file!("probes.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

/// The camera, the places and the cells, then what surfaces read of the probes, the light of the
/// sky on matt surfaces, and the mean of each probe.
fn create_layout(device: &Device, ends: bool) -> BindGroupLayout {
    use wgpu::BindingType as T;
    let read = T::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only: true },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let picture = |view_dimension| T::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let layers = picture(wgpu::TextureViewDimension::D2Array);
    let types = [
        uniform_type(),
        uniform_type(),
        T::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: FORMAT,
            view_dimension: wgpu::TextureViewDimension::D3,
        },
        uniform_type(),
        read,
        layers,
        layers,
        T::Sampler(wgpu::SamplerBindingType::Filtering),
        read,
        picture(wgpu::TextureViewDimension::Cube),
        layers,
    ];
    let types = (0..).zip(types).chain(ends.then(|| (SEEN, seen_type())));
    layout_of(device, "Light Around The Air", types)
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    #[test]
    fn the_shader_is_valid() {
        for ends in [false, true] {
            let source = super::source(ends);
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            let flags = naga::valid::ValidationFlags::all();
            naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
                .validate(&module)
                .expect("valid");
        }
    }
}
