//! The mark of a surface that the reflections of the screen leave out (REQ-RND-175), as the
//! card stores it: every number that a half float holds, and those between. Skipped without a
//! GPU.

use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass};
use crate::RenderContext;

const WIDTH: u32 = 512;
/// The bits of 1 as a half float. Those of the numbers from 0 to it are the smaller ones.
const ONE: u16 = 0x3c00;
/// How many numbers are looked at from each half float on, up to the next.
const PARTS: usize = 7;

/// Draws each number into a picture as the G-buffer has it, without the mark and with it, and
/// then reads both as the lights do.
const SOURCE: &str = "
@group(0) @binding(0) var<storage, read> numbers: array<f32>;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> found: array<vec4<f32>>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment fn store(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let index = u32(at.y) * WIDTH + u32(at.x);
    let place = vec2<f32>(numbers[min(index, arrayLength(&numbers) - 1u)], 0.0);
    return vec4<f32>(place, with_left_out(place));
}
@compute @workgroup_size(8, 8) fn read_back(@builtin(global_invocation_id) at: vec3<u32>) {
    let index = at.y * WIDTH + at.x;
    if index >= arrayLength(&found) {
        return;
    }
    let stored = textureLoad(picture, at.xy, 0);
    let marks = vec2<f32>(f32(is_left_out(stored.xy)), f32(is_left_out(stored.zw)));
    found[index] = vec4<f32>(flat_part(stored.xy).x, flat_part(stored.zw).x, marks);
}
";

/// The number that the bits of a half float from 0 to 1 stand for.
fn from_half(bits: u16) -> f32 {
    let (power, rest) = (i32::from(bits >> 10), f32::from(bits & 1023) / 1024.0);
    if power == 0 {
        return rest * 2f32.powi(-14);
    }
    (1.0 + rest) * 2f32.powi(power - 15)
}

/// Every half float from 0 to 1, and of the numbers between it and the next those where one
/// rounding goes over to the other: right beside it, on both sides of the middle, and right
/// before the next.
fn numbers() -> Vec<f32> {
    let from = |bits: u16| -> [f32; PARTS] {
        let (low, high) = (from_half(bits), from_half((bits + 1).min(ONE)));
        let middle = f32::midpoint(low, high);
        let (after, before) = (low.next_up().min(high), high.next_down().max(low));
        let around = [
            middle.next_down().max(low),
            middle,
            middle.next_up().min(high),
        ];
        let part = low + (high - low) * 0.3;
        [low, after, part, around[0], around[1], around[2], before]
    };
    (0..=ONE).flat_map(from).collect()
}

/// How the card brings a number between two half floats to one of them, by what it made of those
/// right after the middle.
fn rounding(numbers: &[f32], found: &[[f32; 4]]) -> &'static str {
    let after_middle = numbers.iter().zip(found).skip(PARTS - 2).step_by(PARTS);
    let up = after_middle
        .filter(|(number, read)| read[0] > **number)
        .count();
    match up {
        0 => "cuts off",
        up if up == usize::from(ONE) => "rounds to the nearest",
        _ => "rounds to the nearest in a part of the range",
    }
}

fn store_pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule) -> wgpu::RenderPipeline {
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("store"),
            targets: &[Some(wgpu::TextureFormat::Rgba16Float.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn picture(device: &wgpu::Device, count: usize) -> wgpu::TextureView {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let picture = device.make_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: WIDTH,
            height: (count as u32).div_ceil(WIDTH),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    picture.create_view(&Default::default())
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &[(u32, wgpu::BindingResource<'_>)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = resources
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

/// The numbers as the G-buffer has them.
fn draw(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    module: &wgpu::ShaderModule,
    numbers: &[f32],
) -> wgpu::TextureView {
    let input = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(numbers),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let view = picture(device, numbers.len());
    let pipeline = store_pipeline(device, module);
    let layout = pipeline.get_bind_group_layout(0);
    let group = group(device, &layout, &[(0, input.as_entire_binding())]);
    let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            resolve_target: None,
            ops: wgpu::Operations::default(),
            depth_slice: None,
        })],
        ..Default::default()
    });
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw_counted(0..3, 0..1);
    drop(pass);
    view
}

/// What the lights read of each number: without the mark and with it, and whether each has it.
fn stored(context: &RenderContext, numbers: &[f32]) -> Vec<[f32; 4]> {
    let device = &context.device;
    let source = SOURCE.replace("WIDTH", &format!("{WIDTH}u")) + &shader_file!("octahedral.wgsl");
    let module = crate::shader::create_shader_module(device, &source, "The mark as stored");
    let buffer = |usage| {
        device.make_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size_of::<[f32; 4]>() as u64 * numbers.len() as u64,
            usage,
            mapped_at_creation: false,
        })
    };
    let found = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let mut encoder = device.create_command_encoder(&Default::default());
    let view = draw(device, &mut encoder, &module, numbers);
    let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("read_back"),
        compilation_options: Default::default(),
        cache: None,
    });
    let resources = [
        (1, wgpu::BindingResource::TextureView(&view)),
        (2, found.as_entire_binding()),
    ];
    let group = group(device, &pipeline.get_bind_group_layout(0), &resources);
    let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(WIDTH / 8, view.texture().height().div_ceil(8), 1);
    drop(pass);
    encoder.copy_buffer_to_buffer(&found, 0, &read, 0, read.size());
    context.queue.submit([encoder.finish()]);
    floats(device, &read)
}

fn floats(device: &wgpu::Device, read: &wgpu::Buffer) -> Vec<[f32; 4]> {
    read.slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    let waited = device.poll(wgpu::PollType::wait_indefinitely());
    waited.expect("the GPU answers");
    let bytes = read.slice(..).get_mapped_range().expect("mapped");
    bytemuck::cast_slice(&bytes).to_vec()
}

/// Criterion 4: the mark takes nothing from the normal beside it. What the lights read is the
/// number that they read without the mark, whichever way the card brings a number to a half
/// float: for each half float, with zero and 1, and on both sides of every place where the
/// rounding goes over from one to the next.
#[test]
fn req_rnd_175_the_mark_takes_no_step_from_the_normal_beside_it() {
    let Some(context) = crate::pass::test_context() else {
        return;
    };
    let above = numbers();
    let below: Vec<f32> = above.iter().map(|number| -number).collect();
    let info = context.adapter.get_info();
    let mut apart = Vec::new();
    for (all, name) in [(above, "above 0"), (below, "below 0")] {
        let found = stored(&context, &all);
        if name == "above 0" {
            println!(
                "{:?}, {}: {}",
                info.backend,
                info.name,
                rounding(&all, &found)
            );
        }
        for (number, read) in all.iter().zip(&found) {
            let [plain, marked, plain_has, marked_has] = *read;
            assert_eq!(
                [plain_has, marked_has],
                [0.0, 1.0],
                "the mark of {number:e}"
            );
            if plain != marked {
                apart.push((*number, plain, marked));
            }
        }
    }
    let first = &apart[..apart.len().min(8)];
    assert!(
        apart.is_empty(),
        "{} numbers, such as {first:?}",
        apart.len()
    );
}
