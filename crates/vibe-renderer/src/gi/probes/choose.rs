//! Which probes a frame measures: those that were not measured often enough yet (ADR-0213).
//!
//! The GPU chooses them, because only it knows how often each probe was measured. After the grid
//! moved with the view, these are the probes of the cells that are new.

use wgpu::{BindGroup, BindGroupLayout, Buffer, ComputePass, ComputePipeline, Device};

use super::super::grid::{MAX_PROBES, PROBES_PER_FRAME};
use super::super::surfaces::SURFACE_PROBES;
use super::super::volumes::MAX_VOLUME_PROBES;
use super::bindings::{compute_with, group};
use super::resources::ProbeResources;
use crate::shader;

/// Probes that are looked at together, and blocks of them at most, as in `probe_turns.wgsl`.
const BLOCK: u32 = 64;
const MOST_BLOCKS: u32 = 256;
const _: () = assert!(MAX_PROBES + MAX_VOLUME_PROBES <= BLOCK * MOST_BLOCKS);
const _: () = assert!(MAX_PROBES + SURFACE_PROBES <= BLOCK * MOST_BLOCKS);
/// Rows of the buffer of the rays before the first ray: how many probes were chosen, which ones,
/// and the blocks.
pub(super) const RAYS_AT: u32 = 1 + PROBES_PER_FRAME + MOST_BLOCKS;

/// The passes that choose the probes of a frame.
pub(super) struct Choose {
    layout: BindGroupLayout,
    count_due: ComputePipeline,
    choose: ComputePipeline,
    list_due: ComputePipeline,
    group: BindGroup,
}

impl Choose {
    pub fn new(device: &Device, resources: &ProbeResources, rays: &Buffer) -> Self {
        let layout = layout(device);
        let module = shader::create_shader_module(device, &source(), "Probe Choice");
        let pipeline = |entry| compute_with(device, &module, entry, Some(&layout));
        Self {
            count_due: pipeline("count_due"),
            choose: pipeline("choose"),
            list_due: pipeline("list_due"),
            group: bindings(device, &layout, resources, rays),
            layout,
        }
    }

    /// Goes on with other buffers of the probes.
    pub fn set_resources(&mut self, device: &Device, resources: &ProbeResources, rays: &Buffer) {
        self.group = bindings(device, &self.layout, resources, rays);
    }

    /// Lists the probes for the passes that measure, out of all `probes`.
    pub fn run(&self, pass: &mut ComputePass<'_>, probes: u32) {
        let blocks = probes.div_ceil(BLOCK);
        pass.set_bind_group(0, &self.group, &[]);
        let passes = [
            (&self.count_due, blocks),
            (&self.choose, 1),
            (&self.list_due, blocks),
        ];
        for (pipeline, groups) in passes {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(groups, 1, 1);
        }
    }
}

fn bindings(
    device: &Device,
    layout: &BindGroupLayout,
    resources: &ProbeResources,
    rays: &Buffer,
) -> BindGroup {
    let bindings = [
        resources.grid.as_entire_binding(),
        resources.states.as_entire_binding(),
        rays.as_entire_binding(),
        resources.volumes.as_entire_binding(),
    ];
    group(device, layout, bindings)
}

fn layout(device: &Device) -> BindGroupLayout {
    let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
    let types = [
        wgpu::BufferBindingType::Uniform,
        storage(false),
        storage(false),
        storage(true),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Probe Choice"),
        entries: &entries,
    })
}

fn source() -> String {
    [
        shader_file!("probe_choose.wgsl"),
        shader_file!("probe_turns.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("probe_volume_list.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

#[cfg(test)]
mod tests;
