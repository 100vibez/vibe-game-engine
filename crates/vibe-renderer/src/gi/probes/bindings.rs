//! The pipelines and bind groups of the passes that measure the probes.

use wgpu::{BindGroup, BindGroupLayout, Buffer, ComputePipeline, Device, Sampler};

use super::resources::{ProbeResources, DEPTH_PIXELS};
use super::storage;
use crate::work::CountedDevice;

/// Creates the pipeline of `main`, with values for constants that the shader may override.
pub(super) fn compute_with_constants(
    device: &Device,
    module: &wgpu::ShaderModule,
    constants: &[(&str, f64)],
) -> ComputePipeline {
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("main"),
        layout: None,
        module,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants,
            ..Default::default()
        },
        cache: None,
    })
}

/// Creates a pipeline. Without a layout, it follows from what the shader uses.
pub(super) fn compute_with(
    device: &Device,
    module: &wgpu::ShaderModule,
    entry: &str,
    layout: Option<&BindGroupLayout>,
) -> ComputePipeline {
    let layout = layout.map(|layout| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        })
    });
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: layout.as_ref(),
        module,
        entry_point: Some(entry),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    })
}

/// Creates a bind group whose bindings are numbered in the order of the resources.
pub(super) fn group<const N: usize>(
    device: &Device,
    layout: &BindGroupLayout,
    resources: [wgpu::BindingResource<'_>; N],
) -> BindGroup {
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Probes"),
        layout,
        entries: &entries(resources),
    })
}

/// Bindings that are numbered in the order of the resources.
pub(super) fn entries<const N: usize>(
    resources: [wgpu::BindingResource<'_>; N],
) -> Vec<wgpu::BindGroupEntry<'_>> {
    (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect()
}

pub(super) fn create_read_group(
    device: &Device,
    trace: &ComputePipeline,
    resources: &ProbeResources,
    sampler: &Sampler,
) -> BindGroup {
    let bindings = [
        resources.grid.as_entire_binding(),
        resources.states.as_entire_binding(),
        wgpu::BindingResource::TextureView(&resources.light),
        wgpu::BindingResource::TextureView(&resources.depth),
        wgpu::BindingResource::Sampler(sampler),
        resources.volumes.as_entire_binding(),
        resources.work.as_entire_binding(),
    ];
    group(device, &trace.get_bind_group_layout(0), bindings)
}

/// The layout of the three passes that add the rays to the probes. They share a group.
pub(super) fn update_layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let writable = || buffer(wgpu::BufferBindingType::Storage { read_only: false });
    let picture = || wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: wgpu::TextureFormat::Rgba16Float,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    let types = [
        buffer(wgpu::BufferBindingType::Uniform),
        writable(),
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
        writable(),
        writable(),
        picture(),
        picture(),
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
        wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension: wgpu::TextureViewDimension::D2Array,
        },
        writable(),
        writable(),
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
        label: Some("Probe Update Layout"),
        entries: &entries,
    })
}

pub(super) fn create_update_group(
    device: &Device,
    layout: &BindGroupLayout,
    resources: &ProbeResources,
    rays: &Buffer,
) -> BindGroup {
    let light = &resources.light_memory;
    let depth = storage(
        device,
        "Probe Depth Memory",
        resources.capacity * DEPTH_PIXELS.pow(2),
        8,
    );
    let bindings = [
        resources.grid.as_entire_binding(),
        resources.states.as_entire_binding(),
        rays.as_entire_binding(),
        light.as_entire_binding(),
        depth.as_entire_binding(),
        wgpu::BindingResource::TextureView(&resources.measured_light),
        wgpu::BindingResource::TextureView(&resources.measured_depth),
        resources.volumes.as_entire_binding(),
        wgpu::BindingResource::TextureView(&resources.last_light),
        resources.layer_memory.as_entire_binding(),
        resources.work.as_entire_binding(),
    ];
    group(device, layout, bindings)
}
