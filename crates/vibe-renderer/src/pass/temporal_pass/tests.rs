//! What the pass writes for the passes after it (REQ-RND-021). Skipped without a GPU.

use std::sync::Arc;

use super::*;
use crate::brdf_lut::f32_to_f16;
use crate::pass::{test_context, KeptBindGroups, TargetViews};
use crate::taa::SAMPLE_PLACES;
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
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> Arc<TextureView> {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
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

/// Rows without a gap, so a width has to be a multiple of 32.
fn layout(width: u32, pixel_bytes: u32) -> wgpu::TexelCopyBufferLayout {
    wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(width * pixel_bytes),
        rows_per_image: None,
    }
}

/// Reads the picture back as the bits of its floats.
fn read<Pixel: bytemuck::AnyBitPattern>(
    device: &Device,
    queue: &wgpu::Queue,
    picture: &TextureView,
) -> Vec<Pixel> {
    let pixel_bytes = std::mem::size_of::<Pixel>() as u32;
    let size = picture.texture().size();
    let buffer = device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(size.width * size.height * pixel_bytes),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        picture.texture().as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: layout(size.width, pixel_bytes),
        },
        size,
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

/// What the pass reads: the picture, a depth of zero, and a motion of zero until it is written.
fn resources(device: &Device, hdr: &Arc<TextureView>) -> PassResources {
    let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let motion_usage = attachment | wgpu::TextureUsages::COPY_DST;
    let size = [hdr.texture().width(), hdr.texture().height()];
    let motion = crate::pass::MOTION_VECTORS_FORMAT;
    PassResources {
        targets: TargetViews {
            hdr: Some(hdr.clone()),
            depth: Some(target(
                device,
                size,
                wgpu::TextureFormat::Depth32Float,
                attachment,
            )),
            motion_vectors: Some(target(device, size, motion, motion_usage)),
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

/// The number that the bits of a 16-bit float stand for, from 0.0001 on.
fn from_half(bits: u16) -> f32 {
    let (power, rest) = (i32::from((bits >> 10) & 31), f32::from(bits & 1023));
    (1.0 + rest / 1024.0) * 2f32.powi(power - 15)
}

/// What the pass writes in each of `frames` frames of a still picture `width` pixels wide, or
/// nothing without a GPU.
fn smoothed(pixels: &[[u16; 4]], width: u32, frames: usize) -> Option<Vec<Vec<[u16; 4]>>> {
    smoothed_frames(&vec![pixels; frames], width, 0.0)
}

/// What the pass writes for each of these pictures, one after the other. Each pixel was `motion`
/// of the width further to the right in the frame before.
fn smoothed_frames(
    pictures: &[&[[u16; 4]]],
    width: u32,
    motion: f32,
) -> Option<Vec<Vec<[u16; 4]>>> {
    let frames = run_frames(pictures, width, motion)?;
    Some(frames.into_iter().map(|frame| frame.0).collect())
}

/// The picture and the history, as the bits of their floats, after each of these pictures.
type Written = (Vec<[u16; 4]>, Vec<[u32; 4]>);

fn run_frames(pictures: &[&[[u16; 4]]], width: u32, motion: f32) -> Option<Vec<Written>> {
    let context = test_context()?;
    let (device, queue) = (context.device, context.queue);
    let size = [width, pictures[0].len() as u32 / width];
    let usages = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC;
    let hdr = target(&device, size, HDR_FORMAT, usages);
    let mut resources = resources(&device, &hdr);
    let moved = resources.targets.motion_vectors.as_ref();
    let moved = moved.expect("there is a motion").texture();
    queue.upload_texture(
        moved.as_image_copy(),
        bytemuck::cast_slice(&vec![[motion, 0.0]; pictures[0].len()]),
        layout(width, 8),
        moved.size(),
    );
    let pass = TemporalPass::new(&device, size[0], size[1]);
    // Textures that can be read back.
    let history_usage = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC;
    let histories = [0, 1].map(|_| target(&device, size, HISTORY_FORMAT, history_usage));
    pass.state
        .lock()
        .expect("no test has failed")
        .history
        .pictures = histories.clone().map(|view| (*view).clone());
    let mut bind_groups = KeptBindGroups::new(&device);
    let run = |(frame, &pixels): (u64, &&[[u16; 4]])| {
        queue.upload_texture(
            hdr.texture().as_image_copy(),
            bytemuck::cast_slice(pixels),
            layout(width, 8),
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
        let written = &histories[(frame % 2) as usize];
        (read(&device, &queue, &hdr), read(&device, &queue, written))
    };
    Some((1..).zip(pictures).map(run).collect())
}

// REQ-RND-021: the light of a still surface is neither darker nor brighter after the mixing.
#[test]
fn req_rnd_021_the_light_of_a_surface_stays_what_it_is() {
    let pixels: Vec<[u16; 4]> = (0..SIZE * SIZE)
        .map(|i| light(i % SIZE, i / SIZE))
        .collect();
    // The first frame has nothing to mix with, the others have.
    let Some(frames) = smoothed(&pixels, SIZE, 4) else {
        return;
    };
    for (frame, after) in (1..).zip(&frames) {
        assert_eq!(
            changed(&pixels, after),
            (0, 0),
            "darker and brighter lights in frame {frame}"
        );
    }
}

// REQ-RND-021: a still pixel gets its own history. A place that goes through the coordinates of
// the picture and back comes out a little beside the pixel, for widths that are no power of two.
// Beside a dark pixel, the squeezed light of a bright one loses a part of its brightness by that.
#[test]
fn req_rnd_021_a_still_pixel_reads_its_own_history_and_nothing_beside_it() {
    let width = 1920;
    let stripe = |i: u32| {
        if (i % width / 4).is_multiple_of(2) {
            3000.0
        } else {
            0.01
        }
    };
    let pixels: Vec<[u16; 4]> = (0..width * 16)
        .map(|i| [stripe(i), stripe(i), stripe(i), 1.0].map(f32_to_f16))
        .collect();
    let Some(frames) = smoothed(&pixels, width, 6) else {
        return;
    };
    let light = |frame: &[[u16; 4]], i: usize| from_half(frame[i][0]);
    let row = 8 * width as usize;
    let change = |i| (light(&frames[5], i) / light(&frames[0], i) - 1.0).abs();
    let most = (row..row + width as usize).map(change).fold(0.0, f32::max);
    assert!(most < 0.002, "a still light changes by {most} of itself");
}

/// What a pixel remembers about the limits of its history: the last seven bits of red and green,
/// and the last eight of blue.
fn memory([red, green, blue, _]: [u32; 4]) -> u32 {
    (red & 127) | (green & 127) << 7 | (blue & 255) << 14
}

// REQ-RND-021, criterion 9: the bits in the history come back as they were written.
#[test]
fn req_rnd_021_a_still_pixel_remembers_a_cut_for_one_round() {
    // In the lower half, green and blue have no light at all.
    let picture = |strength: f32| -> Vec<[u16; 4]> {
        let pixel = |i: u32| {
            let [red, green, blue, alpha] = light(i % SIZE, i / SIZE).map(from_half);
            let others = if i < SIZE * SIZE / 2 { strength } else { 0.0 };
            [red * strength, green * others, blue * others, alpha].map(f32_to_f16)
        };
        (0..SIZE * SIZE).map(pixel).collect()
    };
    let (bright, dark) = (picture(1.0), picture(0.5));
    let mut pictures = vec![bright.as_slice(); 4];
    pictures.extend(vec![dark.as_slice(); 20]);
    let Some(frames) = run_frames(&pictures, SIZE, 0.0) else {
        return;
    };
    let middles = (0..SQUARES * SQUARES).map(|square| {
        let (column, row) = (square % SQUARES, square / SQUARES);
        ((row * SQUARE + SQUARE / 2) * SIZE + column * SQUARE + SQUARE / 2) as usize
    });
    let round = (1 << SAMPLE_PLACES) - 1;
    for (frame, (_, history)) in frames.iter().enumerate() {
        // The light changes in frame 4. The cut moves up by one bit in each frame, and the pixel
        // learns for eight.
        let expected = match frame.checked_sub(4) {
            Some(since) => {
                (8_u32.saturating_sub(since as u32) << SAMPLE_PLACES) | ((1 << since) & round)
            }
            None => 0,
        };
        for at in middles.clone() {
            let found = memory(history[at]);
            assert_eq!(found, expected, "frame {frame}, pixel {at}");
        }
    }
}

// REQ-RND-021, criterion 11: what repeats is not taken for what the samples miss.
#[test]
fn req_rnd_021_a_thin_light_that_blinks_goes_on_blinking() {
    const WIDTH: usize = 32;
    let grey = |light: f32| [light, light, light, 1.0].map(f32_to_f16);
    let picture = |line: f32| -> Vec<[u16; 4]> {
        let pixel = |i| grey(if i % WIDTH == WIDTH / 2 { line } else { 0.1 });
        (0..WIDTH * WIDTH).map(pixel).collect()
    };
    let (dark, bright) = (picture(0.1), picture(0.8));
    for period in [2, 4, 8, 16, 32] {
        let on = |frame: usize| frame % period < period / 2;
        let pictures: Vec<&[[u16; 4]]> = (0..320)
            .map(|frame| if on(frame) { &bright[..] } else { &dark })
            .collect();
        let Some(frames) = smoothed_frames(&pictures, WIDTH as u32, 0.0) else {
            return;
        };
        let mean = |lit: bool| {
            let of_line = |frame: usize| from_half(frames[frame][WIDTH * WIDTH / 2 + WIDTH / 2][0]);
            let seen = (160..320).filter(|frame| on(*frame) == lit).map(of_line);
            (seen.sum::<f32>() / 80.0 - 0.1) / 0.7
        };
        let (lit, unlit) = (mean(true), mean(false));
        assert!(lit > 0.15, "{period} frames: {lit} of the light is there");
        assert!(unlit < 0.02, "{period} frames: {unlit} is left in the dark");
    }
}

/// The brightness that bloom gets from a grey pixel: that of the picture, and the alpha.
fn for_bloom(pixel: [u16; 4]) -> f32 {
    let more = match pixel[3] {
        0 | 0x8000 => 0.0,
        bits => from_half(bits),
    };
    from_half(pixel[0]) + more
}

// REQ-RND-103, criterion 7
#[test]
fn req_rnd_103_a_single_sparkle_does_not_glow() {
    // Still, and in motion at a pixel whose former place is inside the picture and at one where it
    // is outside, as at the edge of the picture while the camera turns.
    for (motion, column) in [(0.0, 16), (0.5, 8), (0.5, 24)] {
        a_sparkle_does_not_glow(motion, column);
    }
}

fn a_sparkle_does_not_glow(motion: f32, column: usize) {
    let grey = |light: f32| [light, light, light, 1.0].map(f32_to_f16);
    let dark = vec![grey(0.1); 32 * 32];
    let mut sparkle = dark.clone();
    sparkle[16 * 32 + column] = grey(4000.0);
    let mut pictures = vec![dark.as_slice(); 20];
    pictures[10] = &sparkle;
    let Some(frames) = smoothed_frames(&pictures, 32, motion) else {
        return;
    };
    let glow =
        |frame: &Vec<[u16; 4]>| -> f32 { frame.iter().map(|pixel| for_bloom(*pixel) - 0.1).sum() };
    let most = frames.iter().map(glow).fold(0.0, f32::max);
    assert!(
        most < 0.01 * 4000.0,
        "motion {motion}, column {column}: bloom gets {most} of a sparkle of 4000"
    );
    let after = glow(&frames[11]);
    assert!(
        after < 1.0,
        "motion {motion}, column {column}: {after} is left in the next frame"
    );
}
