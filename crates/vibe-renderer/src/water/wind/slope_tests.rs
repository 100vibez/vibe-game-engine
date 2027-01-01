//! How steep the ripples are that `ripples_at` of `surface/water_wind.wgsl` gives, on the graphics
//! card (REQ-RND-164, criterion 3).

use super::*;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// What `water_wind.wgsl` takes from the files around it, and a sum over many places of the water.
/// A compute shader has no neighbours to take a difference from, so it is told the size of a pixel.
const AROUND: &str = "
struct WaterView {
    wave: vec4f,
    waves: array<vec4f, 16>,
    origin: vec4f,
    air: vec4f,
    across: vec4f,
    down: vec4f,
    has_map: vec4f,
}
@group(0) @binding(0) var<uniform> water: WaterView;
@group(0) @binding(1) var<storage, read_write> sums: array<f32>;
@group(0) @binding(2) var<uniform> pixel: vec4f;
@group(0) @binding(3) var depth_map: texture_2d<f32>;
@group(0) @binding(4) var linear_sampler: sampler;
@group(0) @binding(5) var capture: texture_2d<f32>;
@group(0) @binding(6) var capture_depth: texture_depth_2d;
override wave_count: i32 = 12;
override tilts: i32 = 8;
const WATER_F0: f32 = 0.02;
fn ripple_normal(p: vec2f) -> vec3f { return vec3f(0., 1., 0.); }
fn water_fresnel(incident: vec3f, normal: vec3f) -> f32 { return WATER_F0; }
fn mirrored_place(uv: vec2f, depth: f32) -> vec3f { return vec3f(uv, depth); }
fn picture_position(p: vec3f) -> vec2f { return p.xz; }

// Each group of 64 has places of its own, some metres from the next.
@compute @workgroup_size(1)
fn slopes(@builtin(global_invocation_id) id: vec3u) {
    var sum = 0.;
    let corner = vec2f(f32(id.x * 37u % 61u) - 29.13, f32(id.y * 19u % 59u) - 26.77)
        + vec2f(id.yx) * 1.618;
    for (var i = 0u; i < 64u; i++) {
        let p = corner + vec2f(f32(i % 8u), f32(i / 8u)) * 0.0371;
        let normal = ripples_at(vec3f(p.x, 0., p.y));
        sum += dot(normal.xz, normal.xz) / (normal.y * normal.y) + 2. * spread;
    }
    sums[id.y * 64u + id.x] = sum / 64.;
}
";

/// The shader with so many waves.
fn pipeline(device: &wgpu::Device, count: usize) -> wgpu::ComputePipeline {
    let ripples = include_str!("../../shaders/surface/water_wind.wgsl")
        .replace("dpdx(p.xz)", "vec2f(pixel.x, 0.)")
        .replace("dpdy(p.xz)", "vec2f(0., pixel.x)");
    let source = [AROUND, &ripples].concat();
    let module = crate::shader::create_shader_module(device, &source, "Slopes");
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("slopes"),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants: &[("wave_count", count as f64)],
            ..Default::default()
        },
        cache: None,
    })
}

/// The mean square slope of the water in a wind, seen with pixels of this size in metres: what is
/// in the normals and what is in the roughness.
fn slope_of(wind: &WaterWind, count: usize, pixel: f32) -> Option<f32> {
    let context = crate::pass::test_context()?;
    let (device, queue) = (&context.device, &context.queue);
    let uniform = wind.uniform(count, 0.0, Vec3::ZERO);
    let mut view: Vec<f32> = vec![1.0, 0.0, 0.0, 0.0];
    view.extend_from_slice(bytemuck::cast_slice(bytemuck::bytes_of(&uniform)));
    view.extend([0.0; 12]);
    let buffer = |contents: &[f32], usage| {
        device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(contents),
            usage,
        })
    };
    let kept = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
    let sums = buffer(&[0.0; 64 * 64], kept);
    let water = buffer(&view, wgpu::BufferUsages::UNIFORM);
    let size = buffer(&[pixel, 0.0, 0.0, 0.0], wgpu::BufferUsages::UNIFORM);
    let (_, map) = crate::texture_utils::create_default_normal_texture(device, queue);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
    let resources = [
        water.as_entire_binding(),
        sums.as_entire_binding(),
        size.as_entire_binding(),
        wgpu::BindingResource::TextureView(&map),
        wgpu::BindingResource::Sampler(&sampler),
    ];
    let entries = (0..).zip(resources);
    let entries = entries.map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
    let pipeline = pipeline(device, count);
    let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries.collect::<Vec<_>>(),
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(64, 64, 1);
    drop(pass);
    let sums = read_back((device, queue), encoder, &sums);
    assert!(sums.iter().all(|sum| sum.is_finite() && *sum > 0.0));
    Some(sums.iter().sum::<f32>() / sums.len() as f32)
}

/// The numbers in `buffer`, after the work of `encoder`.
fn read_back(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    mut encoder: wgpu::CommandEncoder,
    buffer: &wgpu::Buffer,
) -> Vec<f32> {
    let read = device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: buffer.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(buffer, 0, &read, 0, buffer.size());
    queue.submit([encoder.finish()]);
    let slice = read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    let waited = device.poll(wgpu::PollType::wait_indefinitely());
    waited.expect("the GPU answers");
    bytemuck::cast_slice(&slice.get_mapped_range().expect("mapped")).to_vec()
}

// The crests come in groups, and what a pixel cannot show goes into the roughness. Neither makes the
// water steeper than the wind does.
#[test]
fn req_rnd_164_the_drawn_water_is_as_steep_as_the_wind_at_any_size_of_a_pixel() {
    let wind = WaterWind {
        gusts: 0.0,
        ..WaterWind::default()
    };
    let expected = mean_square_slope(wind.speed) * wind.share() as f32;
    for (count, pixel) in [(12, 0.002), (12, 0.01), (12, 0.2), (4, 0.002), (16, 0.002)] {
        let Some(slope) = slope_of(&wind, count, pixel) else {
            return;
        };
        println!("{count} waves, pixels of {pixel} m: {slope:.5} for {expected:.5}");
        assert!((slope / expected - 1.0).abs() < 0.03, "{slope}, {expected}");
    }
}
