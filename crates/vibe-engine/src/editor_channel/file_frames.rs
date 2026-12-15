//! Frames through a file that the game and the editor open (ADR-0103): the game reads each
//! frame back from the GPU and writes it into the file, the editor reads it and uploads it to
//! its GPU. The file is in a folder that the system keeps in memory where it has one, and in
//! the temporary folder elsewhere, whose pages the system keeps in memory as they are used.
//! It works with every GPU and every driver, and needs no code of a system or a backend.

mod sender;
mod writer;

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub(crate) use sender::FileFrameSender;

use super::frames::FrameReceiver;
use super::{FrameSet, FrameStore, FRAME_FORMAT};

/// The folder of the files of frames: one that the system keeps in memory, where there is
/// one, or the temporary folder.
pub(super) fn frames_folder() -> PathBuf {
    let memory = Path::new("/dev/shm");
    if cfg!(target_os = "linux") && memory.is_dir() {
        return memory.to_path_buf();
    }
    std::env::temp_dir()
}

/// The bytes of a row of `width` pixels, padded as a copy from a texture to a buffer needs.
pub(super) fn row_bytes(width: u32) -> u32 {
    (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

/// Creates the file of a set of `bytes`.
pub(super) fn create_file(path: &Path, bytes: u64) -> Result<File, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .and_then(|file| file.set_len(bytes).map(|()| file));
    file.map_err(|error| format!("Cannot make the frames file {}: {error}", path.display()))
}

/// Writes `bytes` into `file` at `offset`.
pub(super) fn write_at(mut file: &File, bytes: &[u8], offset: u64) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(bytes)
}

/// The editor's end: reads a frame from the file and uploads it into a texture of its own.
pub struct FileFrameReceiver {
    frames: FrameSet,
    row_bytes: u32,
    file: File,
    /// The bytes of the last frame that was read.
    bytes: Vec<u8>,
    texture: Option<wgpu::Texture>,
    /// The slots of the frames copied since they were last returned.
    copied: Vec<u32>,
}

impl FileFrameReceiver {
    /// Opens the file of `frames`.
    ///
    /// # Errors
    ///
    /// When the file cannot be opened.
    pub fn open(frames: &FrameSet) -> Result<Self, String> {
        let FrameStore::File { path, row_bytes } = &frames.store else {
            return Err("the frames are not in a file".to_owned());
        };
        let file = File::open(path)
            .map_err(|error| format!("Cannot open the frames {}: {error}", path.display()))?;
        Ok(Self {
            frames: frames.clone(),
            row_bytes: *row_bytes,
            file,
            bytes: Vec::new(),
            texture: None,
            copied: Vec::new(),
        })
    }

    /// The pixels of the frame of `slot`, row after row without the unused bytes: 4 bytes for
    /// each pixel, from the top left.
    ///
    /// # Errors
    ///
    /// When the frame cannot be read.
    pub fn rgba(&mut self, slot: u32) -> Result<Vec<u8>, String> {
        self.read(slot)?;
        let used = self.frames.width as usize * 4;
        let mut pixels = Vec::with_capacity(used * self.frames.height as usize);
        for row in self.bytes.chunks_exact(self.row_bytes as usize) {
            pixels.extend_from_slice(&row[..used]);
        }
        Ok(pixels)
    }

    /// Reads the frame of `slot` into the bytes.
    fn read(&mut self, slot: u32) -> Result<(), String> {
        if slot >= self.frames.slots {
            let slots = self.frames.slots;
            return Err(format!("the frames have {slots} slots, not slot {slot}"));
        }
        let frame_bytes = self.frames.frame_bytes(self.row_bytes);
        self.bytes.resize(frame_bytes as usize, 0);
        let offset = frame_bytes * u64::from(slot);
        let mut file = &self.file;
        file.seek(SeekFrom::Start(offset))
            .and_then(|_| file.read_exact(&mut self.bytes))
            .map_err(|error| format!("Cannot read the frame of slot {slot}: {error}"))
    }

    /// The texture of the frames on `device`, made the first time.
    fn texture(&mut self, device: &wgpu::Device) -> wgpu::Texture {
        let (width, height) = (self.frames.width, self.frames.height);
        let texture = self.texture.get_or_insert_with(|| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Frame of the Game"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FRAME_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[wgpu::TextureFormat::Rgba8Unorm],
                texture_binding_view_dimension: None,
            })
        });
        texture.clone()
    }
}

impl FrameReceiver for FileFrameReceiver {
    fn set(&self) -> &FrameSet {
        &self.frames
    }

    fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<wgpu::Texture, String> {
        self.read(slot)?;
        let texture = self.texture(device);
        queue.write_texture(
            texture.as_image_copy(),
            &self.bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.row_bytes),
                rows_per_image: Some(self.frames.height),
            },
            texture.size(),
        );
        // The frame is copied: the editor does not read the slot again.
        self.copied.push(slot);
        Ok(texture)
    }

    fn returned(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.copied)
    }

    fn close(&mut self) -> Vec<u32> {
        self.returned()
    }
}
