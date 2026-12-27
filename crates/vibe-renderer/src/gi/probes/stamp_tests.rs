//! How a probe tells whether the scene or the light changed since it was measured, on the GPU.

use super::mix_tests::read_back;
use crate::gi::transition::ProbeGrids;
use crate::gi::{ProbeGrid, ProbeGridUniform, Schedule, ViewLine, VolumeLayout};
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

const ENTRY: &str = "
@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read> probe_volumes: array<ProbeVolume>;
@group(0) @binding(2) var<storage, read_write> kept: array<vec4<u32>>;

// Stores the bits of the first frame, and says in the second what a probe of it is worth.
@compute @workgroup_size(1)
fn first_main() {
    kept[0].x = stamp_of_now() | 1u | (77u << 24u);
}

@compute @workgroup_size(1)
fn then_main() {
    let state = ProbeState(vec3<f32>(0.0), 100.0, probe_place(0u).cell, kept[0].x);
    kept[1] = bitcast<vec4<u32>>(vec4<f32>(f32(begins_anew(state, 0u)), valid_samples(state, 0u), valid_distances(state, 0u), 0.0));
}
";

fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    entry: &str,
) -> wgpu::ComputePipeline {
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module,
        entry_point: Some(entry),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    })
}

/// Whether a probe that was measured 100 times in the first frame, and its distances 77 times,
/// begins anew in the second, and how often both count as measured then. `None` without a GPU.
fn after(frames: [ProbeGridUniform; 2]) -> Option<(bool, f32, f32)> {
    let context = crate::pass::test_context()?;
    let (device, queue) = (&context.device, &context.queue);
    let source = [
        ENTRY,
        crate::gi::ONLY_VOLUMES,
        &shader_file!("probe_common.wgsl"),
        &shader_file!("octahedral.wgsl"),
    ]
    .concat();
    let module = crate::shader::create_shader_module(device, &source, "Probe Stamp");
    let buffer = |contents: &[u8], usage| {
        device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage,
        })
    };
    let storage = wgpu::BufferUsages::STORAGE;
    let volumes = buffer(&[0; 64], storage);
    let kept = buffer(&[0; 32], storage | wgpu::BufferUsages::COPY_SRC);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    for (frame, entry) in frames.into_iter().zip(["first_main", "then_main"]) {
        let grids = ProbeGrids {
            now: frame,
            ..ProbeGrids::none()
        };
        let grids = buffer(bytemuck::bytes_of(&grids), wgpu::BufferUsages::UNIFORM);
        let pipeline = pipeline(device, &module, entry);
        let all = [&grids, &volumes, &kept];
        let entries: Vec<_> = (0..)
            .zip(all)
            .filter(|(binding, _)| entry == "then_main" || *binding != 1)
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
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    let floats = read_back(device, queue, encoder, &kept);
    Some((floats[4] > 0.0, floats[5], floats[6]))
}

// A torch that flickers changes the light in every frame: 524,288 times in two and a half hours.
// The probe goes on with the distances that it knows (criterion 8).
#[test]
fn req_rnd_105_a_probe_goes_on_however_often_the_light_changed() {
    let grid = ProbeGrid::for_scene(
        glam::Vec3::ZERO,
        glam::Vec3::ONE,
        ViewLine::at(glam::Vec3::ZERO),
    );
    let (probes, volumes) = (grid.probes(), VolumeLayout::default());
    let mut schedule = Schedule::default();
    schedule.begin_anew(probes, true);
    for times in [1, 524_287, 1, 700_000, 20_000_000] {
        for _ in 1..times {
            schedule.restart(probes);
        }
        // The probe is measured in every frame while the light changes.
        let before = schedule.next_frame(&grid, &volumes);
        schedule.restart(probes);
        let now = schedule.next_frame(&grid, &volumes);
        let Some(found) = after([before, now]) else {
            return;
        };
        assert_eq!(found, (false, 4.0, 77.0), "after {times} more changes");
    }
    let before = schedule.next_frame(&grid, &volumes);
    let same = schedule.next_frame(&grid, &volumes);
    assert_eq!(after([before, same]), Some((false, 100.0, 77.0)));
    schedule.begin_anew(probes, true);
    let other_scene = schedule.next_frame(&grid, &volumes);
    assert_eq!(after([same, other_scene]), Some((true, 0.0, 0.0)));
}
