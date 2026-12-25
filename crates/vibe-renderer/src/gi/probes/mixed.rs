//! One set of probes in place of two while the picture passes from older probes (ADR-0140).
//!
//! The copy and the probes being measured are mixed once for each probe, by the weight of the
//! frame, and surfaces read the mixed set alone. Each place then reads eight probes, as at
//! rest, and not sixteen (issue #1324). The depths are not mixed: `probe_mix.wgsl` says why.

use wgpu::{BindGroupLayout, ComputePipeline, Device};

use super::super::grid::ProbeGridUniform;
use super::bindings::{compute_with, entries};
use super::resources::ProbeResources;
use crate::pass::KeptBindGroups;
use crate::shader;
use crate::timing::TimedEncoder;

/// The passes that mix the light and the states of the two sets.
pub(super) struct MixedProbes {
    layout: BindGroupLayout,
    light: ComputePipeline,
    states: ComputePipeline,
}

impl MixedProbes {
    pub fn new(device: &Device) -> Self {
        let layout = layout(device);
        let module = shader::create_shader_module(device, &source(), "Mixed Probes");
        let pipeline = |entry| compute_with(device, &module, entry, Some(&layout));
        let (light, states) = (pipeline("mix_light"), pipeline("mix_states"));
        Self {
            layout,
            light,
            states,
        }
    }

    /// Mixes the probes of the grid and of the volumes of `frame`.
    pub fn mix(
        &self,
        groups: &mut KeptBindGroups,
        encoder: &mut wgpu::CommandEncoder,
        resources: &ProbeResources,
        frame: &ProbeGridUniform,
    ) {
        let picture = |view| wgpu::BindingResource::TextureView(view);
        let group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Mixed Probes"),
            layout: &self.layout,
            entries: &entries([
                resources.grid.as_entire_binding(),
                resources.states.as_entire_binding(),
                picture(&resources.both_light),
                picture(&resources.mixed_light),
                resources.volumes.as_entire_binding(),
            ]),
        });
        let probes = frame.count.iter().product::<i32>().unsigned_abs() + frame.volume_probes;
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Mixed Probes"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&self.light);
        pass.dispatch_workgroups(probes, 1, 1);
        pass.set_pipeline(&self.states);
        pass.dispatch_workgroups(probes.div_ceil(64), 1, 1);
    }
}

fn source() -> String {
    [
        shader_file!("probe_mix.wgsl"),
        shader_file!("probe_common.wgsl"),
    ]
    .concat()
}

fn layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let sets = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let picture = wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: wgpu::TextureFormat::Rgba16Float,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    let types = [
        buffer(wgpu::BufferBindingType::Uniform),
        buffer(wgpu::BufferBindingType::Storage { read_only: false }),
        sets,
        picture,
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Mixed Probes"),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    #[test]
    fn the_shader_is_valid() {
        let module = naga::front::wgsl::parse_str(&super::source()).expect("parses");
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .expect("valid");
    }
}
