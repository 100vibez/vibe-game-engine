//! How the light of the copy and of the probes being measured is mixed, as the shaders mix it
//! (`mix_probe_light` and `mix_shared_probe_light` in `probes.wgsl`), on the GPU (ADR-0140).

use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

const ENTRY: &str = "
struct MixCase {
    old: vec4<f32>,
    now: vec4<f32>,
    weight: vec4<f32>,
}

@group(0) @binding(20) var<storage, read> cases: array<MixCase>;
@group(0) @binding(21) var<storage, read_write> mixed: array<vec4<f32>>;

// The light of each case once a surface has read it: mixed from the light itself, and from
// the sums of light times shares that the volume light pass keeps, divided by the trust as
// `probes_screen.wgsl` divides them.
@compute @workgroup_size(1)
fn mix_main(@builtin(global_invocation_id) id: vec3<u32>) {
    let item = cases[id.x];
    let weight = item.weight.x;
    let old = ProbeLight(item.old.rgb, 2.0 * item.old.rgb, item.old.a);
    let now = ProbeLight(item.now.rgb, 2.0 * item.now.rgb, item.now.a);
    let light = mix_probe_light(old, now, weight);
    mixed[3u * id.x] = vec4<f32>(light.first, light.trust);
    let old_shared = ProbeLight(old.first * old.trust, old.second * old.trust, old.trust);
    let now_shared = ProbeLight(now.first * now.trust, now.second * now.trust, now.trust);
    let pooled = mix_shared_probe_light(old_shared, now_shared, weight);
    let taken = select(vec3<f32>(0.0), pooled.first / pooled.trust, pooled.trust > 0.0);
    let second = select(vec3<f32>(0.0), pooled.second / pooled.trust, pooled.trust > 0.0);
    mixed[3u * id.x + 1u] = vec4<f32>(taken, pooled.trust);
    mixed[3u * id.x + 2u] = vec4<f32>(second, 0.0);
}
";

/// A light and its trust.
type Light = ([f32; 3], f32);

/// The light that a surface reads for each case of (old, now, weight), mixed from the light
/// and from the shared sums, and the second light of the latter. `None` without a GPU.
fn mixed(cases: &[(Light, Light, f32)]) -> Option<Vec<[f32; 4]>> {
    let context = crate::pass::test_context()?;
    let (device, queue) = (&context.device, &context.queue);
    let data: Vec<[f32; 12]> = cases
        .iter()
        .map(|((o, ot), (n, nt), w)| {
            [
                o[0], o[1], o[2], *ot, n[0], n[1], n[2], *nt, *w, 0.0, 0.0, 0.0,
            ]
        })
        .collect();
    let buffer = |contents: &[u8], usage| {
        device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage,
        })
    };
    let out = vec![0u8; cases.len() * 3 * 16];
    let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
    let buffers = [
        buffer(bytemuck::cast_slice(&data), wgpu::BufferUsages::STORAGE),
        buffer(&out, storage),
    ];
    let pipeline = pipeline(device);
    let entries: Vec<_> = (20..)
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
        pass.dispatch_workgroups(cases.len() as u32, 1, 1);
    }
    let floats = read_back(device, queue, encoder, &buffers[1]);
    Some(floats.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect())
}

/// The pipeline of `ENTRY`, with the probes of the shader of the rays.
fn pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let source = [ENTRY.to_string(), super::trace_source()].concat();
    let module = crate::shader::create_shader_module(device, &source, "Probe Mix");
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("mix_main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    })
}

/// The floats of `buffer`, after the work of `encoder`.
pub(in crate::gi) fn read_back(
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

const RED: [f32; 3] = [1.0, 0.0, 0.0];
const GREEN: [f32; 3] = [0.0, 1.0, 0.0];

// ADR-0140: the volume light pass keeps sums of light times shares, which a surface divides
// by the trust. Mixed as they are, they give what the light mixed by its trust gives; a
// second weighting by the trust, as in the first draft, kept the old light whole where the
// probes being measured were not trusted yet.
#[test]
fn the_shared_sums_are_mixed_as_the_light_is() {
    let cases = [
        // Unequal partial trust, halfway: 0.5 of red at 1 and 0.5 of green at 0.25.
        ((RED, 1.0), (GREEN, 0.25), 0.5, ([0.8, 0.2, 0.0], 0.625)),
        // Old light trusted, the new not yet, halfway: half the trust, the old light.
        ((RED, 1.0), (GREEN, 0.0), 0.5, (RED, 0.5)),
        // The end of the passage, where the new probes give nothing: nothing.
        ((RED, 1.0), (GREEN, 0.0), 1.0, ([0.0; 3], 0.0)),
        // Its beginning: the copy alone.
        ((RED, 0.5), (GREEN, 1.0), 0.0, (RED, 0.5)),
        // No light in the copy: the probes being measured alone, whatever the weight.
        ((RED, 0.0), (GREEN, 0.25), 0.3, (GREEN, 0.25)),
    ];
    let asked: Vec<_> = cases.iter().map(|(o, n, w, _)| (*o, *n, *w)).collect();
    let Some(found) = mixed(&asked) else {
        return;
    };
    for (i, (.., (light, trust))) in cases.iter().enumerate() {
        let expected = [light[0], light[1], light[2], *trust];
        let second = [2.0 * light[0], 2.0 * light[1], 2.0 * light[2], 0.0];
        let rows = [(found[3 * i], expected), (found[3 * i + 1], expected)];
        let rows = rows.into_iter().chain([(found[3 * i + 2], second)]);
        for (got, want) in rows {
            // Without trust, a surface takes nothing of the light: only the trust counts.
            let light = if *trust > 0.0 { 0..4 } else { 3..4 };
            let close = light.into_iter().all(|c| (got[c] - want[c]).abs() < 1e-5);
            assert!(close, "case {i}: {got:?}, not {want:?}");
        }
    }
}

// The shader of the test above, checked without a GPU.
#[test]
fn the_shader_of_the_mixing_test_is_valid() {
    use wgpu::naga;
    let source = [ENTRY.to_string(), super::trace_source()].concat();
    let module = naga::front::wgsl::parse_str(&source).expect("parses");
    let flags = naga::valid::ValidationFlags::all();
    naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
        .validate(&module)
        .expect("valid");
}
