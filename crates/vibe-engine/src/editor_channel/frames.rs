//! The frames that a game hands to the editor: the interface of both ends, which each way of
//! passing frames has (ADR-0076, decision 1). Frames go through a file everywhere
//! ([`super::FileFrameSender`], ADR-0103), as IOSurfaces on macOS (ADR-0137), or as shared
//! Vulkan memory on Linux (ADR-0169). The editor offers the kinds it can open ([`StoreKind`]).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{FileFrameReceiver, GameListener};

/// The format of the frames: 8 bits for each of red, green, blue and alpha, in sRGB, as the
/// editor's Viewport has its picture. A view of `Rgba8Unorm` can be made of a texture that
/// [`FrameReceiver::show`] gives, for a painter that mixes colours as they are stored.
pub const FRAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// A set of frames that the game made for one size, as [`super::ToEditor::Frames`] names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameSet {
    /// The number of the set, counted from 1 in a run of the game.
    pub set: u32,
    /// The width of each frame, in pixels.
    pub width: u32,
    /// The height of each frame, in pixels.
    pub height: u32,
    /// How many frames the set has; a frame is named by its slot, from 0.
    pub slots: u32,
    /// Where the frames are.
    pub store: FrameStore,
}

/// Vulkan's identity of the physical GPU and driver, common to both processes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VulkanGpuId {
    /// Device UUID reported by Vulkan.
    pub device: [u8; 16],
    /// Driver UUID reported by Vulkan.
    pub driver: [u8; 16],
}

/// Where the frames of a set are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameStore {
    /// In a file that both the game and the editor open (ADR-0103). The frames follow one
    /// another, from slot 0; each is `height` rows of `row_bytes` bytes, from the top row
    /// down, and each row has the pixels of [`FRAME_FORMAT`] from the left, followed by unused
    /// bytes up to `row_bytes`.
    File {
        /// The file.
        path: PathBuf,
        /// The bytes of a row: at least 4 for each pixel, a multiple of 256.
        row_bytes: u32,
    },
    /// In IOSurfaces of the GPU whose registry id is `gpu`, on macOS (ADR-0137), one for each
    /// slot. The game sends their Mach ports to the editor's service before it names the set.
    Surface {
        /// The registry id of the GPU (`MTLDevice.registryID`).
        gpu: u64,
    },
    /// In Vulkan memory shared using opaque file descriptors (ADR-0169).
    Vulkan {
        /// The device and driver that exported the memory.
        gpu: VulkanGpuId,
    },
}

/// A kind of frames that the editor can open, as it tells the game in
/// [`super::ToGame::Stores`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoreKind {
    /// Frames through a file, [`FrameStore::File`], which every editor can open.
    File,
    /// IOSurfaces, [`FrameStore::Surface`], of the editor's GPU, whose ports the game sends to
    /// the editor's Mach service.
    Surface {
        /// The registry id of the editor's GPU (`MTLDevice.registryID`); the game makes
        /// surfaces only when it draws on the same GPU.
        gpu: u64,
        /// The name of the editor's service with the bootstrap server.
        service: String,
    },
    /// Vulkan memory, sent over a private Unix socket before Frames.
    Vulkan {
        /// The editor's Vulkan device and driver.
        gpu: VulkanGpuId,
        /// The private socket of this Play.
        socket: PathBuf,
    },
}

impl FrameSet {
    /// The bytes of one frame in a [`FrameStore::File`], whose rows are `row_bytes` long.
    #[must_use]
    pub fn frame_bytes(&self, row_bytes: u32) -> u64 {
        u64::from(row_bytes) * u64::from(self.height)
    }
}

/// The game's end of a way of passing frames: the textures that it draws into, and the
/// handing over of a frame that it drew.
pub(crate) trait FrameSender: Send + Sync {
    /// Makes the frames of the set number `set` at the size `size`, width and height, on
    /// `device`, in place of those before, and describes them for the editor.
    fn make(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        set: u32,
    ) -> Result<FrameSet, String>;

    /// The texture into which the frame of `slot` is drawn, of [`FRAME_FORMAT`] and the size
    /// of the set; `None` before a set was made.
    fn target(&self, slot: u32) -> Option<wgpu::Texture>;

    /// Acquires a returned shared slot before the renderer draws into it.
    fn prepare(&mut self, _: &wgpu::Device, _: &wgpu::Queue, _: u32) -> Result<(), String> {
        Ok(())
    }

    /// Tracks a slot returned by the editor, including of a retired set.
    fn taken(&mut self, _: u32, _: u32) {}

    /// Latches fallback on an error of an active Vulkan set and reports whether it did so.
    fn failed(&mut self, _: &str) -> bool {
        false
    }

    /// Returns true if this refusal names a Vulkan set, including one already replaced.
    fn refused_vulkan(&mut self, _: u32) -> bool {
        false
    }

    /// Starts handing the frame of `slot`, which was drawn and submitted, over to the editor,
    /// without waiting for the GPU. [`FrameSender::finished`] says when it is in place.
    fn submit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String>;

    /// The slots whose frames are in place for the editor since the last call, waiting up to
    /// `wait` for the GPU to finish the oldest frame first.
    fn finished(
        &mut self,
        device: &wgpu::Device,
        wait: std::time::Duration,
    ) -> Result<Vec<u32>, String>;

    /// The editor said which kinds of frames it can open; the next set that is made may be
    /// one of them.
    fn offered(&mut self, _kinds: &[StoreKind]) {}

    /// The editor could not open the frames of the set made last; the next set is made in a
    /// file.
    fn refused(&mut self) {}
}

/// The editor's end of a way of passing frames: makes a frame that the game handed over a
/// texture of the editor's device.
pub trait FrameReceiver: Send {
    /// The set of frames that this receiver opened.
    fn set(&self) -> &FrameSet;

    /// Makes the frame of `slot` a texture of `device`, of [`FRAME_FORMAT`] and the size of
    /// the set, that can be shown and copied, and gives it. After this the editor can say
    /// [`super::ToGame::Taken`].
    ///
    /// # Errors
    ///
    /// When the frame cannot be read.
    fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<wgpu::Texture, String>;

    /// The slots of frames that were shown and that the editor no longer reads, since the last
    /// call: to be returned to the game with [`super::ToGame::Taken`]. A frame that `show`
    /// copied is returned at once. A frame that `show` gives in place is read until the next
    /// is shown and the GPU has finished the editor's frames that read it; until then the
    /// editor says [`super::ToGame::Shown`] for it.
    fn returned(&mut self) -> Vec<u32>;

    /// The slots that the receiver still holds, when the editor stops showing its set: the
    /// game made a new one and does not draw into these again.
    fn close(&mut self) -> Vec<u32>;

    /// Confirms that the texture returned by show will replace the displayed frame.
    ///
    /// # Errors
    ///
    /// When releasing the previous shared frame fails.
    fn presented(&mut self, _: u32) -> Result<(), String> {
        Ok(())
    }

    /// Releases an acquired but unshown frame after the caller failed to show it.
    fn discard(&mut self) {}

    /// Whether a slot still needs a GPU completion before Taken.
    fn holds(&self, _: u32) -> bool {
        false
    }

    /// Closes unused imports when a set is replaced or refused.
    fn stop_accepting(&mut self) {}

    /// Retires a displayed shared set after the replacement has been shown.
    fn retire(&mut self) {}

    /// Whether this retired receiver still has a displayed or GPU-read slot.
    fn has_held(&self) -> bool {
        false
    }
}

/// The GPU on which the editor shows the frames of a game, as the channel names it: what
/// the game needs to know to share its frames with that GPU (ADR-0137).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameGpu {
    /// The registry id of the GPU (`MTLDevice.registryID`), when the backend is Metal.
    metal: Option<u64>,
    vulkan: Option<VulkanGpuId>,
}

impl FrameGpu {
    /// The GPU of `device`.
    #[must_use]
    pub fn of(device: &wgpu::Device) -> Self {
        #[cfg(target_os = "macos")]
        let metal = super::surface_frames::registry_id(device);
        #[cfg(not(target_os = "macos"))]
        let metal = {
            let _ = device;
            None
        };
        #[cfg(target_os = "linux")]
        let vulkan = super::vulkan_frames::gpu_id(device, false);
        #[cfg(not(target_os = "linux"))]
        let vulkan = None;
        Self { metal, vulkan }
    }
}

impl GameListener {
    /// The kinds of frames that the editor can show on `gpu`, for [`super::ToGame::Stores`]:
    /// frames through a file always, plus a shared store when the GPU supports it. The
    /// listener registers the Mach service or private Unix socket on the first offer.
    pub fn stores(&mut self, gpu: Option<FrameGpu>) -> Vec<StoreKind> {
        let mut kinds = Vec::new();
        #[cfg(target_os = "macos")]
        if let Some(kind) = gpu
            .and_then(|gpu| gpu.metal)
            .and_then(|id| self.surface_store(id))
        {
            kinds.push(kind);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = gpu;
        #[cfg(target_os = "linux")]
        if let Some(kind) = gpu
            .and_then(|gpu| gpu.vulkan)
            .and_then(|gpu| self.vulkan_store(gpu))
        {
            kinds.push(kind);
        }
        kinds.push(StoreKind::File);
        kinds
    }

    /// Opens the frames of `set` for the editor, with the receiver of its kind of store.
    ///
    /// # Errors
    ///
    /// When the frames cannot be opened, such as a file that is not there, or IOSurfaces that
    /// did not come.
    pub fn open_receiver(&self, set: &FrameSet) -> Result<Box<dyn FrameReceiver>, String> {
        match &set.store {
            FrameStore::File { .. } => Ok(Box::new(FileFrameReceiver::open(set)?)),
            #[cfg(target_os = "linux")]
            FrameStore::Vulkan { .. } => {
                let service = self.vulkan.as_ref().ok_or("no Vulkan memory was offered")?;
                let transfer = service
                    .receive(&self.key, set.set)
                    .map_err(|error| error.to_string())?;
                Ok(Box::new(super::vulkan_frames::VulkanReceiver::open(
                    set, transfer,
                )?))
            }
            #[cfg(not(target_os = "linux"))]
            FrameStore::Vulkan { .. } => Err("shared Vulkan frames are frames of Linux".into()),
            #[cfg(target_os = "macos")]
            FrameStore::Surface { .. } => {
                let service = self.surfaces.as_ref().ok_or("no IOSurfaces were offered")?;
                Ok(Box::new(service.open(set, &self.key)?))
            }
            #[cfg(not(target_os = "macos"))]
            FrameStore::Surface { .. } => Err("IOSurfaces are frames of macOS".to_owned()),
        }
    }
}

#[cfg(target_os = "macos")]
impl GameListener {
    /// IOSurfaces of the GPU whose registry id is `gpu`, when the editor's service for them
    /// can be registered.
    fn surface_store(&mut self, gpu: u64) -> Option<StoreKind> {
        if self.surfaces.is_none() {
            match super::surface_frames::SurfaceService::check_in(&self.key) {
                Ok(service) => self.surfaces = Some(service),
                Err(error) => {
                    log::warn!("The game's frames will go through a file: {error}");
                    return None;
                }
            }
        }
        let service = self.surfaces.as_ref()?.name().to_owned();
        Some(StoreKind::Surface { gpu, service })
    }
}

#[cfg(target_os = "linux")]
impl GameListener {
    fn vulkan_store(&mut self, gpu: VulkanGpuId) -> Option<StoreKind> {
        if self.vulkan.is_none() {
            let pid = self.expected_pid?;
            match super::vulkan_frames::Service::new(pid) {
                Ok(service) => self.vulkan = Some(service),
                Err(error) => {
                    log::warn!("The game's frames will go through a file: {error}");
                    return None;
                }
            }
        }
        let socket = self.vulkan.as_ref()?.path().to_path_buf();
        Some(StoreKind::Vulkan { gpu, socket })
    }
}
