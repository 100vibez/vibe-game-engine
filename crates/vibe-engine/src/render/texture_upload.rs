//! Sends the levels of a texture to the GPU, without losing the GPU when the memory for
//! sending them is not enough (ADR-0032).

use std::collections::VecDeque;

use vibe_renderer::work::CountedDevice;

/// The most bytes that are sent in one buffer.
const LARGEST_PART: usize = 16 << 20;

/// The most bytes in buffers that the GPU has not read yet. Before more are sent, it is
/// waited for. On some GPUs writing becomes slow when more memory is in use (ADR-0032).
const MOST_AT_ONCE: usize = 2 * LARGEST_PART;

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

/// Sends textures, and knows what the GPU may still have to read.
#[derive(Default)]
pub(super) struct Uploads {
    /// The submissions and their bytes, the oldest first.
    sent: VecDeque<(wgpu::SubmissionIndex, usize)>,
}

impl Uploads {
    /// Fills all levels of `texture`, or returns the error if the memory for sending them is
    /// not enough. The contents of the texture are then not complete.
    pub fn fill(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        levels: &[LevelData<'_>],
    ) -> Result<(), wgpu::Error> {
        for part in split(levels, LARGEST_PART) {
            self.make_room(device, part.size);
            // There is none when the GPU is lost, and then nothing to wait for.
            if let Some(submission) = send(device, queue, texture, levels, &part)? {
                self.sent.push_back((submission, part.size));
            }
        }
        Ok(())
    }

    /// Waits until the GPU has read so much that `size` more bytes can be sent.
    fn make_room(&mut self, device: &wgpu::Device, size: usize) {
        while self.bytes() + size > MOST_AT_ONCE {
            let Some((submission, _)) = self.sent.pop_front() else {
                return;
            };
            let wait = wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            };
            if let Err(error) = device.poll(wait) {
                // Only more memory is in use then.
                log::debug!("Not waited for a texture: {error}");
            }
        }
    }

    fn bytes(&self) -> usize {
        self.sent.iter().map(|(_, bytes)| bytes).sum()
    }
}

/// Sends a part of the levels in a buffer of its own.
fn send(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    levels: &[LevelData<'_>],
    part: &Part,
) -> Result<Option<wgpu::SubmissionIndex>, wgpu::Error> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let buffer = device.make_upload_buffer("Texture Upload", part.size as u64);
    if let Some(error) = pollster::block_on(memory.pop()) {
        return Err(error);
    }
    write(&buffer, part, levels);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Texture Upload"),
    });
    for piece in &part.pieces {
        copy(&mut encoder, &buffer, texture, piece, &levels[piece.level]);
    }
    Ok(queue.submit([encoder.finish()]))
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
