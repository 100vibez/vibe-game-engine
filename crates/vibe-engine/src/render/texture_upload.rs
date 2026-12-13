//! Sends the levels of a texture to the GPU, without losing the GPU when the memory for
//! sending them is not enough (ADR-0031).

use vibe_renderer::work::CountedDevice;

/// The most bytes that are sent in one buffer. A large texture needs several: with all its
/// levels it can be larger than the largest buffer that WebGPU guarantees.
const LARGEST_PART: usize = 32 << 20;

/// A level of a texture as it is sent.
pub(super) struct LevelData<'a> {
    pub bytes: &'a [u8],
    /// Bytes of a row of pixels, or of blocks for a compressed texture.
    pub bytes_per_row: u32,
}

impl LevelData<'_> {
    /// Bytes of a row in a buffer from which a texture is filled.
    fn padded_row(&self) -> usize {
        self.bytes_per_row
            .next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) as usize
    }

    fn rows(&self) -> usize {
        self.bytes.len() / self.bytes_per_row as usize
    }
}

/// Some rows of a level, and where they are in their buffer. A row of a compressed texture is
/// a row of blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    level: usize,
    first_row: usize,
    rows: usize,
    offset: usize,
}

/// What is sent in one buffer.
#[derive(Debug, Default, PartialEq)]
struct Part {
    size: usize,
    pieces: Vec<Piece>,
}

/// Fills all levels of `texture`, or returns the error if the memory for sending them is not
/// enough. Nothing is sent then.
pub(super) fn fill_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    levels: &[LevelData<'_>],
) -> Result<(), wgpu::Error> {
    fill_in_parts(device, queue, texture, levels, LARGEST_PART)
}

fn fill_in_parts(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    levels: &[LevelData<'_>],
    largest: usize,
) -> Result<(), wgpu::Error> {
    let parts = split(levels, largest);
    let buffers = parts.iter().map(|part| {
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let buffer = device.make_upload_buffer("Texture Upload", part.size as u64);
        match pollster::block_on(memory.pop()) {
            Some(error) => Err(error),
            None => Ok(buffer),
        }
    });
    let buffers = buffers.collect::<Result<Vec<_>, _>>()?;

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Texture Upload"),
    });
    for (part, buffer) in parts.iter().zip(&buffers) {
        write(buffer, part, levels);
        for piece in &part.pieces {
            copy(&mut encoder, buffer, texture, piece, &levels[piece.level]);
        }
    }
    queue.submit([encoder.finish()]);
    Ok(())
}

/// Divides the rows of all levels into parts of at most `largest` bytes. A row that is larger
/// is a part of its own.
fn split(levels: &[LevelData<'_>], largest: usize) -> Vec<Part> {
    let mut parts = vec![Part::default()];
    for (level, data) in levels.iter().enumerate() {
        let (row, mut first_row) = (data.padded_row(), 0);
        while first_row < data.rows() {
            let part = parts.last_mut().expect("there is a part from the start");
            let free = largest.saturating_sub(part.size) / row;
            if free == 0 && part.size > 0 {
                parts.push(Part::default());
                continue;
            }
            let rows = free.max(1).min(data.rows() - first_row);
            part.pieces.push(Piece {
                level,
                first_row,
                rows,
                offset: part.size,
            });
            part.size += rows * row;
            first_row += rows;
        }
    }
    parts.retain(|part| part.size > 0);
    parts
}

/// Writes the rows of a part into its buffer, each from the place where the GPU expects it.
fn write(buffer: &wgpu::Buffer, part: &Part, levels: &[LevelData<'_>]) {
    let mut view = buffer
        .get_mapped_range_mut(..)
        .expect("the buffer is mapped since it was made");
    for piece in &part.pieces {
        let level = &levels[piece.level];
        let (row, padded) = (level.bytes_per_row as usize, level.padded_row());
        let bytes = &level.bytes[piece.first_row * row..][..piece.rows * row];
        if row == padded {
            view.slice(piece.offset..piece.offset + bytes.len())
                .copy_from_slice(bytes);
            continue;
        }
        for (i, bytes) in bytes.chunks_exact(row).enumerate() {
            let start = piece.offset + i * padded;
            view.slice(start..start + row).copy_from_slice(bytes);
        }
    }
    drop(view);
    buffer.unmap();
}

/// Copies a piece from its buffer to its place in the texture.
fn copy(
    encoder: &mut wgpu::CommandEncoder,
    buffer: &wgpu::Buffer,
    texture: &wgpu::Texture,
    piece: &Piece,
    level: &LevelData<'_>,
) {
    // The last levels are smaller than a block, but a whole block is copied.
    let size = texture
        .size()
        .mip_level_size(piece.level as u32, wgpu::TextureDimension::D2)
        .physical_size(texture.format());
    let (_, row_height) = texture.format().block_dimensions();
    encoder.copy_buffer_to_texture(
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: piece.offset as u64,
                bytes_per_row: Some(level.padded_row() as u32),
                rows_per_image: None,
            },
        },
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: piece.level as u32,
            origin: wgpu::Origin3d {
                x: 0,
                y: piece.first_row as u32 * row_height,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d {
            height: piece.rows as u32 * row_height,
            ..size
        },
    );
}

#[cfg(test)]
mod tests;
