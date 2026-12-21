//! The game's end of frames through a file: it draws into a texture of its own, has the GPU
//! read each frame back while it draws the next, and a thread writes the frame into the slot
//! of the file.

use std::path::PathBuf;
use std::time::Duration;

use super::super::frames::FrameSender;
use super::super::{FrameSet, FrameStore, FRAME_FORMAT};
use super::writer::{Job, Work, Writer};
use super::{create_file, frames_folder, row_bytes};

/// How many frames a set has: one that the game draws, one that the GPU reads back while the
/// game draws the next, one that waits for the editor, and one that the editor reads
/// (ADR-0103, "The pacing"). With three, the game waited for a free slot.
const SLOTS: u32 = 4;

/// The game's end of frames through a file.
pub(crate) struct FileFrameSender {
    folder: PathBuf,
    current: Option<Current>,
}

/// The frames of one size.
struct Current {
    frames: FrameSet,
    row_bytes: u32,
    path: PathBuf,
    texture: wgpu::Texture,
    /// The buffer of each slot that its frame is read back into.
    readbacks: Vec<wgpu::Buffer>,
    /// The slots whose frames are read back and not yet written into the file, with the
    /// submission of each copy, oldest first.
    pending: Vec<(u32, wgpu::SubmissionIndex)>,
    writer: Writer,
}

impl Drop for Current {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Default for FileFrameSender {
    fn default() -> Self {
        Self::new(frames_folder())
    }
}

impl FileFrameSender {
    /// Writes the files of its frames into `folder`. The default writes them into a folder
    /// that the system keeps in memory, `/dev/shm` on Linux, or the temporary folder.
    #[must_use]
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            current: None,
        }
    }
}

impl FrameSender for FileFrameSender {
    fn make(
        &mut self,
        device: &wgpu::Device,
        (width, height): (u32, u32),
        set: u32,
    ) -> Result<FrameSet, String> {
        // The file of the frames before goes first.
        self.current = None;
        let row_bytes = row_bytes(width);
        // Concurrent test games share a process and each starts with set one.
        #[cfg(test)]
        let name = format!("vibe-frames-{}-{set}.rgba", uuid::Uuid::new_v4());
        #[cfg(not(test))]
        let name = format!("vibe-frames-{}-{set}.rgba", std::process::id());
        let path = self.folder.join(name);
        let frames = FrameSet {
            set,
            width,
            height,
            slots: SLOTS,
            store: FrameStore::File {
                path: path.clone(),
                row_bytes,
            },
        };
        let frame_bytes = frames.frame_bytes(row_bytes);
        let file = create_file(&path, frame_bytes * u64::from(SLOTS))?;
        let writer = Writer::start(file).map_err(|error| error.to_string())?;
        let readbacks = (0..SLOTS)
            .map(|_| readback_buffer(device, frame_bytes))
            .collect();
        self.current = Some(Current {
            frames: frames.clone(),
            row_bytes,
            path,
            texture: frame_texture(device, width, height),
            readbacks,
            pending: Vec::new(),
            writer,
        });
        Ok(frames)
    }

    fn target(&self, _slot: u32) -> Option<wgpu::Texture> {
        self.current.as_ref().map(|current| current.texture.clone())
    }

    fn submit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String> {
        let current = self.current.as_mut().ok_or("no frames were made")?;
        let buffer = current.readbacks.get(slot as usize).ok_or("no such slot")?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Frame for the Editor, Copy"),
        });
        encoder.copy_texture_to_buffer(
            current.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(current.row_bytes),
                    rows_per_image: Some(current.frames.height),
                },
            },
            current.texture.size(),
        );
        // The GPU copies after this frame's drawing, and before the next frame draws into the
        // texture: it does the work of one queue in order.
        let submission = queue.submit(std::iter::once(encoder.finish()));
        let submission = submission.ok_or("the copy of the frame was not submitted")?;
        let jobs = current.writer.jobs();
        let offset = current.frames.frame_bytes(current.row_bytes) * u64::from(slot);
        let read_back = buffer.clone();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |mapped| {
                let job = Job {
                    slot,
                    buffer: read_back,
                    offset,
                    mapped,
                };
                // Nobody waits for frames of a set that is gone.
                let _ = jobs.send(Work::Write(job));
            });
        current.pending.push((slot, submission));
        Ok(())
    }

    fn finished(&mut self, device: &wgpu::Device, wait: Duration) -> Result<Vec<u32>, String> {
        let Some(current) = self.current.as_mut().filter(|c| !c.pending.is_empty()) else {
            return Ok(Vec::new());
        };
        // Only for the oldest frame: the GPU goes on with the newer ones meanwhile.
        let poll = match current.pending.first() {
            Some((_, oldest)) if !wait.is_zero() => wgpu::PollType::Wait {
                submission_index: Some(oldest.clone()),
                timeout: Some(wait),
            },
            _ => wgpu::PollType::Poll,
        };
        match device.poll(poll) {
            Ok(_) | Err(wgpu::PollError::Timeout) => {}
            Err(error) => return Err(error.to_string()),
        }
        let written = current.writer.written(wait);
        let written = written.map_err(|error| format!("{}: {error}", current.path.display()))?;
        current.pending.retain(|(slot, _)| !written.contains(slot));
        Ok(written)
    }
}

/// The texture that the game draws a frame into.
fn frame_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Frame for the Editor"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FRAME_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// A buffer that a frame of `bytes` is read back into.
fn readback_buffer(device: &wgpu::Device, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Frame for the Editor, Read Back"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}
