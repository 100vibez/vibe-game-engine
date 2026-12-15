//! Frames through a file that the game and the editor open (ADR-0103): the game reads each
//! frame back from the GPU and writes it into the file, the editor reads it and uploads it to
//! its GPU. The file is in a folder that the system keeps in memory where it has one, and in
//! the temporary folder elsewhere, whose pages the system keeps in memory as they are used.
//! It works with every GPU and every driver, and needs no code of a system or a backend.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use super::frames::{FrameReceiver, FrameSender};
use super::{FrameSet, FrameStore, FRAME_FORMAT};

/// How many frames a set has. The game draws only after the editor took the last frame, so
/// the frame that it writes is never the one that the editor reads, also with two.
const SLOTS: u32 = 2;

/// The game's end: draws into a texture of its own, reads each frame back and writes it into
/// the slot of the file.
pub(crate) struct FileFrameSender {
    folder: PathBuf,
    current: Option<Current>,
}

/// The frames of one size.
struct Current {
    frames: FrameSet,
    row_bytes: u32,
    file: File,
    path: PathBuf,
    texture: wgpu::Texture,
    readback: wgpu::Buffer,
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

/// The folder of the files of frames: one that the system keeps in memory, where there is
/// one, or the temporary folder.
fn frames_folder() -> PathBuf {
    let memory = Path::new("/dev/shm");
    if cfg!(target_os = "linux") && memory.is_dir() {
        return memory.to_path_buf();
    }
    std::env::temp_dir()
}

/// The bytes of a row of `width` pixels, padded as a copy from a texture to a buffer needs.
fn row_bytes(width: u32) -> u32 {
    (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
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
        let texture = device.create_texture(&wgpu::TextureDescriptor {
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
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Frame for the Editor, Read Back"),
            size: frame_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.current = Some(Current {
            frames: frames.clone(),
            row_bytes,
            file,
            path,
            texture,
            readback,
        });
        Ok(frames)
    }

    fn target(&self, _slot: u32) -> Option<wgpu::Texture> {
        self.current.as_ref().map(|current| current.texture.clone())
    }

    fn hand_over(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String> {
        let current = self.current.as_mut().ok_or("no frames were made")?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Frame for the Editor, Copy"),
        });
        encoder.copy_texture_to_buffer(
            current.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &current.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(current.row_bytes),
                    rows_per_image: Some(current.frames.height),
                },
            },
            current.texture.size(),
        );
        queue.submit(std::iter::once(encoder.finish()));
        let offset = current.frames.frame_bytes(current.row_bytes) * u64::from(slot);
        let written = read_back(device, &current.readback, |bytes| {
            write_at(&current.file, bytes, offset)
        });
        current.readback.unmap();
        written.map_err(|error| format!("{}: {error}", current.path.display()))
    }
}

/// Creates the file of a set of `bytes`.
fn create_file(path: &Path, bytes: u64) -> Result<File, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .and_then(|file| file.set_len(bytes).map(|()| file));
    file.map_err(|error| format!("Cannot make the frames file {}: {error}", path.display()))
}

/// Waits until the GPU has copied into `buffer`, and gives its bytes to `use_bytes`.
fn read_back(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    use_bytes: impl FnOnce(&[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    let slice = buffer.slice(..);
    let (sender, receiver) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| error.to_string())?;
    let mapped = receiver.recv().map_err(|error| error.to_string())?;
    mapped.map_err(|error| error.to_string())?;
    let bytes = slice
        .get_mapped_range()
        .map_err(|error| error.to_string())?;
    use_bytes(&bytes).map_err(|error| error.to_string())
}

/// Writes `bytes` into `file` at `offset`.
fn write_at(mut file: &File, bytes: &[u8], offset: u64) -> std::io::Result<()> {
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
}

impl FileFrameReceiver {
    /// Opens the file of `frames`.
    ///
    /// # Errors
    ///
    /// When the file cannot be opened.
    pub fn open(frames: &FrameSet) -> Result<Self, String> {
        let (path, row_bytes) = match &frames.store {
            FrameStore::File { path, row_bytes } => (path, row_bytes),
        };
        let file = File::open(path)
            .map_err(|error| format!("Cannot open the frames {}: {error}", path.display()))?;
        Ok(Self {
            frames: frames.clone(),
            row_bytes: *row_bytes,
            file,
            bytes: Vec::new(),
            texture: None,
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
        Ok(texture)
    }
}
