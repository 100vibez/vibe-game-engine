//! How much a volume counts at a place, as the shaders compute it (`probe_volume_weight` in
//! `probe_common.wgsl`), on the GPU.

use super::*;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

const ENTRY: &str = "
var<private> probe_grids: ProbeGrids;
@group(0) @binding(0) var<storage, read> probe_volumes: array<ProbeVolume>;
@group(0) @binding(1) var<storage, read> places: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> weights: array<f32>;

@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    weights[id.x] = probe_volume_weight(probe_volumes[0], places[id.x].xyz);
}
";

/// The weights of a volume at `places`, from the shader. `None` without a GPU.
fn weights(volume: &VolumeLayout, places: &[Vec3]) -> Option<Vec<f32>> {
    let context = crate::pass::test_context()?;
    let (device, queue) = (&context.device, &context.queue);
    let volumes = volume.uniform();
    let buffer = |contents: &[u8], usage| {
        device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage,
        })
    };
    let points: Vec<[f32; 4]> = places
        .iter()
        .map(|place| place.extend(0.0).into())
        .collect();
    let size = (places.len() * 4) as u64;
    let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
    let buffers = [
        buffer(bytemuck::cast_slice(&volumes), wgpu::BufferUsages::STORAGE),
        buffer(bytemuck::cast_slice(&points), wgpu::BufferUsages::STORAGE),
        buffer(&vec![0; size as usize], storage),
    ];
    let pipeline = pipeline(device);
    let entries: Vec<_> = (0..)
        .zip(&buffers)
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(places.len() as u32, 1, 1);
    }
    Some(read_back(device, queue, encoder, &buffers[2]))
}

/// The pipeline of `ENTRY`, with the shared part of the probes.
fn pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let source = [
        ENTRY,
        crate::gi::ONLY_VOLUMES,
        include_str!("../../shaders/probe_common.wgsl"),
    ]
    .concat();
    let module = crate::shader::create_shader_module(device, &source, "Volume Weights");
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    })
}

/// The floats of `buffer`, after the work of `encoder`.
fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut encoder: wgpu::CommandEncoder,
    buffer: &wgpu::Buffer,
) -> Vec<f32> {
    let size = buffer.size();
    let read = device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(buffer, 0, &read, 0, size);
    queue.submit([encoder.finish()]);
    read.slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU answers");
    let bytes = read.slice(..).get_mapped_range();
    bytemuck::cast_slice(&bytes.expect("mapped")).to_vec()
}

// REQ-RND-073, criterion 3
#[test]
fn a_volume_counts_fully_in_its_box_and_fades_over_one_spacing_outside() {
    let place = VolumePlace {
        center: Vec3::new(0.0, 1.5, 0.0),
        half_size: Vec3::new(5.0, 1.5, 4.0),
        spacing: 0.5,
    };
    let layout = VolumeLayout::lay_out(&[place], Vec3::ZERO, &VolumeLayout::default());
    let cases = [
        (Vec3::new(0.0, 1.5, 0.0), 1.0),
        // On the faces of the box: the floor, a wall and the ceiling of a room.
        (Vec3::new(1.0, 0.0, 2.0), 1.0),
        (Vec3::new(5.0, 1.0, 0.0), 1.0),
        (Vec3::new(-2.0, 3.0, -4.0), 1.0),
        // Outside, along one axis: a quarter, a half and a whole spacing.
        (Vec3::new(5.125, 1.0, 0.0), 0.75),
        (Vec3::new(0.0, -0.25, 0.0), 0.5),
        (Vec3::new(0.0, 1.0, -4.5), 0.0),
        (Vec3::new(9.0, 1.0, 0.0), 0.0),
        // Outside along two axes: the product.
        (Vec3::new(5.25, 3.25, 0.0), 0.25),
    ];
    let places: Vec<Vec3> = cases.iter().map(|(place, _)| *place).collect();
    let Some(found) = weights(&layout, &places) else {
        return;
    };
    for ((place, expected), weight) in cases.iter().zip(found) {
        assert!(
            (weight - expected).abs() < 1e-5,
            "{place}: {weight}, not {expected}"
        );
    }
}
