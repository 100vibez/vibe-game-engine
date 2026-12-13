//! What the pass writes for the passes after it (REQ-RND-021). Skipped without a GPU.

use std::sync::Arc;

use super::*;
use crate::brdf_lut::f32_to_f16;
use crate::pass::{test_context, KeptBindGroups, TargetViews};
use crate::work::CountedQueue;

/// Each light fills a square of this many pixels, so that the pixels in its middle have only
/// the same light around them.
const SQUARE: u32 = 8;
const SQUARES: u32 = 32;
const SIZE: u32 = SQUARE * SQUARES;

/// The light of a pixel as the bits of 16-bit floats, from 0.004 to 60 over the picture.
fn light(x: u32, y: u32) -> [u16; 4] {
    let part = (y / SQUARE * SQUARES + x / SQUARE) as f32 / (SQUARES * SQUARES) as f32;
    let green = 0.004 * 15_000.0_f32.powf(part);
    [0.71 * green, green, 0.37 * green, 1.0].map(f32_to_f16)
}

fn target(
    device: &Device,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> Arc<TextureView> {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

const LAYOUT: wgpu::TexelCopyBufferLayout = wgpu::TexelCopyBufferLayout {
    offset: 0,
    bytes_per_row: Some(SIZE * 8),
    rows_per_image: None,
};

/// Reads the picture back as the bits of its 16-bit floats.
fn read(device: &Device, queue: &wgpu::Queue, picture: &TextureView) -> Vec<[u16; 4]> {
    let buffer = device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(SIZE * SIZE * 8),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        picture.texture().as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: LAYOUT,
        },
        picture.texture().size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |result| {
        result.expect("the buffer can be read");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU answers");
    let bytes = buffer.slice(..).get_mapped_range();
    let bytes = bytes.expect("the buffer is mapped");
    bytemuck::cast_slice(&bytes).to_vec()
}

/// What the pass reads: the picture, and a depth and a motion that are zero everywhere.
fn resources(device: &Device, hdr: &Arc<TextureView>) -> PassResources {
    let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let motion = crate::pass::MOTION_VECTORS_FORMAT;
    PassResources {
        targets: TargetViews {
            hdr: Some(hdr.clone()),
            depth: Some(target(
                device,
                wgpu::TextureFormat::Depth32Float,
                attachment,
            )),
            motion_vectors: Some(target(device, motion, attachment)),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// How many lights in the middle of their squares are darker than before, and how many brighter.
fn changed(before: &[[u16; 4]], after: &[[u16; 4]]) -> (usize, usize) {
    let middles = (0..SQUARES * SQUARES).map(|square| {
        let (column, row) = (square % SQUARES, square / SQUARES);
        let middle = SQUARE / 2;
        ((row * SQUARE + middle) * SIZE + column * SQUARE + middle) as usize
    });
    let pairs: Vec<(u16, u16)> = middles
        .flat_map(|at| (0..3).map(move |channel| (before[at][channel], after[at][channel])))
        .collect();
    let count = |is: fn(&(u16, u16)) -> bool| pairs.iter().filter(|pair| is(pair)).count();
    (count(|(old, new)| new < old), count(|(old, new)| new > old))
}

// REQ-RND-021: the light of a still surface is neither darker nor brighter after the mixing.
#[test]
fn req_rnd_021_the_light_of_a_surface_stays_what_it_is() {
    let Some(context) = test_context() else {
        return;
    };
    let (device, queue) = (context.device, context.queue);
    let usages = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC;
    let hdr = target(&device, HDR_FORMAT, usages);
    let pixels: Vec<[u16; 4]> = (0..SIZE * SIZE)
        .map(|i| light(i % SIZE, i / SIZE))
        .collect();
    let mut resources = resources(&device, &hdr);
    let pass = TemporalPass::new(&device, SIZE, SIZE);
    let mut bind_groups = KeptBindGroups::new(&device);
    // The first frame has nothing to mix with, the others have.
    for frame in 1..=4 {
        queue.upload_texture(
            hdr.texture().as_image_copy(),
            bytemuck::cast_slice(&pixels),
            LAYOUT,
            hdr.texture().size(),
        );
        resources.frame_index = frame;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut context = NodeContext {
            device: &device,
            queue: &queue,
            encoder: &mut encoder,
            bind_groups: &mut bind_groups,
            frame_index: frame,
            delta_time: 0.0,
            surface_format: HDR_FORMAT,
        };
        pass.run(&mut context, &resources).expect("the pass runs");
        queue.submit([encoder.finish()]);
        let (darker, brighter) = changed(&pixels, &read(&device, &queue, &hdr));
        assert_eq!(
            (darker, brighter),
            (0, 0),
            "darker and brighter lights in frame {frame}"
        );
    }
}
