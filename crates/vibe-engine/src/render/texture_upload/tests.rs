//! What the GPU gets, and what happens when the memory for sending it is not enough. Skipped
//! without a GPU.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::*;
use crate::render::test_gpu::{headless, limited};

const SIDE: u32 = 256;

fn texture(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    mip_level_count: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Takes the memory from which data is sent to the GPU, until a buffer of 64 KB is refused.
/// `None` if the GPU gives more than a limited one should.
fn fill_memory(device: &wgpu::Device) -> Option<Vec<wgpu::Buffer>> {
    let mut size = 64 << 20;
    let mut taken = Vec::new();
    while size >= 64 << 10 {
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        if pollster::block_on(memory.pop()).is_some() {
            size /= 2;
            continue;
        }
        taken.push(buffer);
        if taken.len() > 16 {
            return None;
        }
    }
    Some(taken)
}

// REQ-RND-026, criterion 4
#[test]
fn req_rnd_026_the_gpu_stays_when_only_the_memory_for_sending_is_missing() {
    let Some((device, queue)) = limited() else {
        eprintln!("skipped: the memory of this GPU cannot be limited");
        return;
    };
    let is_lost = Arc::new(AtomicBool::new(false));
    let lost = Arc::clone(&is_lost);
    device.set_device_lost_callback(move |_, _| lost.store(true, Ordering::Relaxed));
    let texture = texture(&device, [SIDE; 2], 1, wgpu::TextureFormat::Rgba8Unorm);
    let bytes = vec![7; (SIDE * SIDE * 4) as usize];
    let level = LevelData {
        bytes: &bytes,
        bytes_per_row: SIDE * 4,
    };
    let Some(taken) = fill_memory(&device) else {
        eprintln!("skipped: this GPU gives more memory than its limit");
        return;
    };
    let filled = Uploads::default().fill(&device, &queue, &texture, &[level]);
    assert!(!is_lost.load(Ordering::Relaxed), "the GPU is lost");
    let Err(error) = filled else {
        // Only the driver decides, and other programs can free memory at any time.
        eprintln!("skipped: the GPU had memory for sending the texture after all");
        return;
    };
    assert!(
        matches!(error, wgpu::Error::OutOfMemory { .. }),
        "another error than the engine handles: {error}"
    );
    drop(taken);
}

/// The rows of a level of `texture`, read back from the GPU.
fn read(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (mip_level, level): (u32, &LevelData<'_>),
) -> Vec<u8> {
    let row = level.padded_row();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * level.rows()) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            mip_level,
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row as u32),
                rows_per_image: None,
            },
        },
        texture
            .size()
            .mip_level_size(mip_level, wgpu::TextureDimension::D2)
            .physical_size(texture.format()),
    );
    queue.submit([encoder.finish()]);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU answers");
    let bytes = buffer.slice(..).get_mapped_range().expect("mapped");
    let rows = bytes.chunks_exact(row);
    rows.flat_map(|bytes| bytes[..level.bytes_per_row as usize].to_vec())
        .collect()
}

/// Every byte arrives at its place, also when a level is sent in several parts, for rows that
/// need padding, and for blocks.
#[test]
fn a_texture_has_the_bytes_that_were_sent() {
    let Some(context) = headless(8, 8) else {
        return;
    };
    let (device, queue) = (&context.device, &context.queue);
    let mut formats = vec![(wgpu::TextureFormat::Rgba8Unorm, 1, 4)];
    if device
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        formats.push((wgpu::TextureFormat::Bc7RgbaUnorm, 4, 16));
    }
    for (format, block, bytes) in formats {
        let (width, height) = (300_u32, 140_u32);
        let texture = texture(device, [width, height], 9, format);
        let contents: Vec<(Vec<u8>, u32)> = (0..9)
            .map(|level| {
                let blocks = |side: u32| (side >> level).max(1).div_ceil(block);
                let row = blocks(width) * bytes;
                let contents = (0..row * blocks(height)).map(|i| (i * 31 + i / 251 + level) as u8);
                (contents.collect(), row)
            })
            .collect();
        let levels = contents.iter().map(|(bytes, row)| LevelData {
            bytes,
            bytes_per_row: *row,
        });
        let levels: Vec<_> = levels.collect();
        for largest in [LARGEST_PART, 20_000] {
            for part in split(&levels, largest) {
                send(device, queue, &texture, &levels, &part).expect("there is memory");
            }
            for (i, level) in (0..).zip(&levels) {
                let found = read(device, queue, &texture, (i, level));
                assert!(found == level.bytes, "level {i} of {format:?}, {largest}");
            }
        }
    }
}

#[test]
fn rows_are_divided_into_parts() {
    let level = |rows: usize, bytes_per_row: u32, bytes: &'static [u8]| LevelData {
        bytes: &bytes[..rows * bytes_per_row as usize],
        bytes_per_row,
    };
    static BYTES: [u8; 4096] = [0; 4096];
    let piece = |level, first_row, rows, offset| Piece {
        level,
        first_row,
        rows,
        offset,
    };
    // Rows of 100 bytes take 256 in the buffer.
    let levels = [level(5, 100, &BYTES), level(1, 50, &BYTES)];
    let parts = split(&levels, 1000);
    assert_eq!(
        parts,
        [
            Part {
                size: 768,
                pieces: vec![piece(0, 0, 3, 0)]
            },
            Part {
                size: 768,
                pieces: vec![piece(0, 3, 2, 0), piece(1, 0, 1, 512)]
            },
        ]
    );
    // A row that is larger than a part is sent alone.
    assert_eq!(split(&[level(2, 1024, &BYTES)], 1000).len(), 2);
}

/// The GPU is waited for before the bytes that it has not read become too many.
#[test]
fn only_so_much_is_sent_at_once() {
    let Some(context) = headless(8, 8) else {
        return;
    };
    let (device, queue) = (&context.device, &context.queue);
    let texture = texture(device, [2048; 2], 1, wgpu::TextureFormat::Rgba8Unorm);
    let bytes = vec![7; 2048 * 2048 * 4];
    let level = || LevelData {
        bytes: &bytes,
        bytes_per_row: 2048 * 4,
    };
    let mut uploads = Uploads::default();
    for sent in [1, 2, 2, 2] {
        let filled = uploads.fill(device, queue, &texture, &[level()]);
        filled.expect("there is memory");
        assert_eq!(uploads.bytes(), sent * bytes.len());
    }
}
