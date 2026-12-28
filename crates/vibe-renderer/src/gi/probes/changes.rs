//! The lights that the rays of the probes look at, and the pass that adds layers of changed light
//! to each other and to the light at rest (ADR-0213).

use wgpu::{BindGroupLayout, Buffer, ComputePass, ComputePipeline, Device, Queue};

use super::bindings::{compute_with, entries};
use super::resources::ProbeResources;
use super::{sources::layers_source, storage};
use crate::light_uniform::LampUniform;
use crate::pass::KeptBindGroups;
use crate::shader;
use crate::work::CountedQueue;

/// Lights that the list has room for at first.
const ROOM: usize = 64;

pub(super) struct Changes {
    merge: ComputePipeline,
    layout: BindGroupLayout,
    /// The lights at rest and those of each layer, one after another.
    lights: Buffer,
}

impl Changes {
    pub fn new(device: &Device) -> Self {
        let module = shader::create_shader_module(device, &layers_source(), "Probe Layers");
        let merge = compute_with(device, &module, "merge", None);
        Self {
            layout: merge.get_bind_group_layout(0),
            merge,
            lights: list(device, ROOM),
        }
    }

    pub fn lights(&self) -> &Buffer {
        &self.lights
    }

    /// Hands the rays another list of lights.
    pub fn set_lights(&mut self, device: &Device, queue: &Queue, lights: &[LampUniform]) {
        let size = size_of_val(lights) as u64;
        if size > self.lights.size() {
            self.lights = list(device, lights.len().next_power_of_two());
        }
        if size > 0 {
            queue.upload_buffer(&self.lights, 0, bytemuck::cast_slice(lights));
        }
    }

    /// Takes the steps of a frame, for every probe there is room for.
    pub fn merge(
        &self,
        groups: &mut KeptBindGroups,
        pass: &mut ComputePass<'_>,
        resources: &ProbeResources,
    ) {
        let bindings = [
            resources.grid.as_entire_binding(),
            resources.states.as_entire_binding(),
            resources.light_memory.as_entire_binding(),
            resources.layer_memory.as_entire_binding(),
            wgpu::BindingResource::TextureView(&resources.last_light),
        ];
        let group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Probe Layers"),
            layout: &self.layout,
            entries: &entries(bindings),
        });
        pass.set_pipeline(&self.merge);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(resources.capacity, 1, 1);
    }
}

fn list(device: &Device, lights: usize) -> Buffer {
    let size = size_of::<LampUniform>() as u64;
    storage(device, "Probe Lights", lights as u32, size)
}

#[cfg(test)]
mod tests;
