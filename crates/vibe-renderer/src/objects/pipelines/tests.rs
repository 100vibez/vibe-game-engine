//! The two ways of reading the maps of a material, on a map whose content is known (REQ-RND-085).
//! Skipped without a GPU.

use crate::pass::test_context;
use crate::shader::{create_material_shader, material_reads};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass, CountedQueue};
use crate::RenderContext;

const SIDE: u32 = 128;
const TEXELS: u32 = 64;
const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// What a pixel reads: `CALL` of the map at coordinates that grow by `STEP` for each pixel.
const SOURCE: &str = "
struct Camera { camera_position: vec4<f32> }
const camera = Camera(vec4<f32>(0.0, 0.0, 0.0, BIAS));
@group(0) @binding(0) var map: texture_2d<f32>;
@group(0) @binding(1) var map_sampler: sampler;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (at.xy - 64.0) * STEP + START;
    place_reads(uv);
    return vec4<f32>(CALL);
}";

/// The picture of `SIDE` pixels that a way of reading gives.
struct Look<'a> {
    hides_repeats: bool,
    /// Coordinates for each pixel, and in the middle.
    step: f32,
    start: [f32; 2],
    bias: f32,
    call: &'a str,
}

fn pipeline(context: &RenderContext, look: &Look) -> wgpu::RenderPipeline {
    let device = &context.device;
    let [x, y] = look.start;
    let source = material_reads(look.hides_repeats).into_owned()
        + &SOURCE
            .replace("BIAS", &format!("{:?}", look.bias))
            .replace("STEP", &format!("{:?}", look.step))
            .replace("START", &format!("vec2<f32>({x:?}, {y:?})"))
            .replace("CALL", look.call);
    let module = create_material_shader(device, &source, "Reads of a map");
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(PICTURE.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn bind_group(
    context: &RenderContext,
    pipeline: &wgpu::RenderPipeline,
    levels: &[Vec<[u8; 4]>],
) -> wgpu::BindGroup {
    let device = &context.device;
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&map(context, levels)),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}

fn draw(context: &RenderContext, levels: &[Vec<[u8; 4]>], look: &Look) -> Vec<[f32; 4]> {
    let device = &context.device;
    let pipeline = pipeline(context, look);
    let group = bind_group(context, &pipeline, levels);
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let target = device.make_texture(&descriptor(SIDE, 1, PICTURE, usage));
    let view = target.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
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
    read(context, encoder, &target)
}

fn descriptor(
    side: u32,
    levels: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    }
}

/// A map whose smaller versions are `levels`, each with its own content.
fn map(context: &RenderContext, levels: &[Vec<[u8; 4]>]) -> wgpu::TextureView {
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let description = descriptor(TEXELS, levels.len() as u32, format, usage);
    let texture = context.device.make_texture(&description);
    for (level, texels) in levels.iter().enumerate() {
        let side = TEXELS >> level;
        let mut place = texture.as_image_copy();
        place.mip_level = level as u32;
        let rows = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(side * 4),
            rows_per_image: None,
        };
        let size = descriptor(side, 1, format, usage).size;
        let bytes = bytemuck::cast_slice(texels);
        context.queue.upload_texture(place, bytes, rows, size);
    }
    texture.create_view(&Default::default())
}

/// The floats of a picture, after the work of `encoder`.
fn read(
    context: &RenderContext,
    mut encoder: wgpu::CommandEncoder,
    picture: &wgpu::Texture,
) -> Vec<[f32; 4]> {
    let buffer = context.device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(SIDE * SIDE * 16),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let to = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout: wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIDE * 16),
            rows_per_image: None,
        },
    };
    encoder.copy_texture_to_buffer(picture.as_image_copy(), to, picture.size());
    context.queue.submit([encoder.finish()]);
    let all = buffer.slice(..);
    all.map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    let polled = context.device.poll(wgpu::PollType::wait_indefinitely());
    polled.expect("the GPU answers");
    bytemuck::cast_slice(&all.get_mapped_range().expect("mapped")).to_vec()
}

/// A map in which every level has one colour, and no two the same.
fn numbered_levels() -> Vec<Vec<[u8; 4]>> {
    let level = |level: u32| {
        let side = (TEXELS >> level) as usize;
        vec![[level as u8 * 40, 255 - level as u8 * 40, 0, 255]; side * side]
    };
    (0..=TEXELS.ilog2()).map(level).collect()
}

/// The largest difference of a channel between two pictures.
fn most_apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    let pairs = one.iter().flatten().zip(other.iter().flatten());
    pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

// Criterion 6: at every boundary of the grid the same smaller version is read as without it, near and
// far, with a bias and without, at negative and positive coordinates.
#[test]
fn req_rnd_085_the_smaller_version_of_a_map_is_the_same_at_every_boundary() {
    let Some(context) = test_context() else {
        return;
    };
    let levels = numbered_levels();
    let starts = [[0.0, 0.0], [-7.3, 5.1], [1000.4, -1000.7]];
    let views = [1.0 / 64.0, 1.0 / 23.0, 1.0 / 8.0]
        .into_iter()
        .flat_map(|step| [0.0, -1.0].map(|bias| (step, bias)))
        .flat_map(|(step, bias)| starts.map(|start| (step, bias, start)));
    for (step, bias, start) in views {
        let [ordinary, varied] = [false, true].map(|hides_repeats| {
            let look = Look {
                hides_repeats,
                step,
                start,
                bias,
                call: "read_map(map, map_sampler, uv)",
            };
            draw(&context, &levels, &look)
        });
        let apart = most_apart(&ordinary, &varied);
        assert!(
            apart <= 1.0 / 255.0,
            "step {step}, bias {bias}, from {start:?}: {apart}"
        );
    }
}

// Criterion 5: a flat map stays flat, and a normal that is mixed from steep ones is finite and not longer
// than 1.
#[test]
fn req_rnd_085_mixed_normals_stay_normals() {
    let Some(context) = test_context() else {
        return;
    };
    let steep = [
        [255, 128, 128, 255],
        [0, 128, 128, 255],
        [128, 255, 128, 255],
    ];
    let maps = [
        (vec![[128, 128, 255, 255]; 64 * 64], true),
        ((0..64 * 64).map(|i| steep[i % 3]).collect(), false),
    ];
    for (map, is_flat) in maps {
        let look = Look {
            hides_repeats: true,
            step: 1.0 / 64.0,
            start: [0.25, -3.5],
            bias: 0.0,
            call: "read_normal(map, map_sampler, uv, 0u), 0.0, 1.0",
        };
        for [x, y, ..] in draw(&context, &[map], &look) {
            let length = x.hypot(y);
            assert!(length <= 1.0001, "{x}, {y}");
            assert!(!is_flat || length < 0.01, "a flat map gives {x}, {y}");
        }
    }
}

// REQ-ASSET-031, criterion 8: both ways of reading take the map as the flags of the object say
// that it holds it. A map of zeros is a level surface when it holds directions with a sign,
// and the steepest slope when it holds numbers from 0 to 1.
#[test]
fn req_asset_031_both_ways_of_reading_take_a_map_with_a_sign() {
    let Some(context) = test_context() else {
        return;
    };
    let map = vec![[0, 0, 255, 255]; 64 * 64];
    for hides_repeats in [false, true] {
        for (flags, is_level) in [("32u", true), ("0u", false)] {
            let call = format!("read_normal(map, map_sampler, uv, {flags}), 0.0, 1.0");
            let look = Look {
                hides_repeats,
                step: 1.0 / 64.0,
                start: [0.25, -3.5],
                bias: 0.0,
                call: &call,
            };
            for [x, y, ..] in draw(&context, std::slice::from_ref(&map), &look) {
                let length = x.hypot(y);
                assert_eq!(
                    length < 0.01,
                    is_level,
                    "{flags}, {hides_repeats}: {x}, {y}"
                );
                assert!(
                    is_level || length > 0.9,
                    "{flags}, {hides_repeats}: {x}, {y}"
                );
            }
        }
    }
}

/// The largest step between pixels beside or below each other.
fn largest_step(picture: &[[f32; 4]]) -> f32 {
    let side = SIDE as usize;
    let steps = (0..side - 1).flat_map(|y| (0..side - 1).map(move |x| y * side + x));
    let step = |i: usize, other: usize| (picture[i][0] - picture[other][0]).abs();
    steps
        .map(|i| step(i, i + 1).max(step(i, i + side)))
        .fold(0.0, f32::max)
}

// Criterion 6: a copy comes and goes without a line. The map is smooth and much enlarged, so only an
// edge of the variation can make a step. The pictures lie on the edges of the triangles: in the middle
// between two corners, and where the copy of the farther one ends.
#[test]
fn req_rnd_085_a_copy_ends_without_a_line() {
    let Some(context) = test_context() else {
        return;
    };
    let wave = |i: u32| (i as f32 / TEXELS as f32 * std::f32::consts::TAU).cos() * 0.5 + 0.5;
    let texel = |i: u32| {
        let light = (wave(i % TEXELS) * wave(i / TEXELS) * 255.0).round() as u8;
        [light, light, light, 255]
    };
    let smooth = [(0..TEXELS * TEXELS).map(texel).collect()];
    // Corners of the grid along one repeat.
    let corners = 12.0_f32.sqrt();
    for corner in 0..16 {
        for way in [0.5, 0.373] {
            let look = Look {
                hides_repeats: true,
                step: 1.0 / 8192.0,
                start: [(corner as f32 + way) / corners, 0.0],
                bias: 0.0,
                call: "read_map(map, map_sampler, uv)",
            };
            let step = largest_step(&draw(&context, &smooth, &look));
            assert!(step <= 0.006, "corner {corner}, {way} of the way: {step}");
        }
    }
}
