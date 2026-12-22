//! The game's choice of frame store (ADR-0137, ADR-0169): shared GPU textures when offered
//! and compatible, with frames through a file when shared textures cannot be used.

use std::time::Duration;

use super::frames::FrameSender;
#[cfg(target_os = "linux")]
use super::{vulkan_frames::VulkanSender, VulkanGpuId};
use super::{FileFrameSender, FrameSet, StoreKind};

/// The sender of the frames that the game uses now.
enum Active {
    File(FileFrameSender),
    #[cfg(target_os = "macos")]
    Surface(super::surface_frames::SurfaceFrameSender),
    #[cfg(target_os = "linux")]
    Vulkan(VulkanSender),
}

impl Active {
    fn sender(&mut self) -> &mut dyn FrameSender {
        match self {
            Self::File(file) => file,
            #[cfg(target_os = "macos")]
            Self::Surface(surface) => surface,
            #[cfg(target_os = "linux")]
            Self::Vulkan(vulkan) => vulkan,
        }
    }

    fn sender_ref(&self) -> &dyn FrameSender {
        match self {
            Self::File(file) => file,
            #[cfg(target_os = "macos")]
            Self::Surface(surface) => surface,
            #[cfg(target_os = "linux")]
            Self::Vulkan(vulkan) => vulkan,
        }
    }
}

/// Makes each set of frames with the best sender that the editor accepts.
pub(crate) struct ChosenSender {
    /// The channel key carried by shared-resource transfers.
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
    key: String,
    /// The editor's GPU and service for IOSurfaces, when it offered them and they were not
    /// refused.
    surfaces: Option<(u64, String)>,
    active: Active,
    #[cfg(target_os = "linux")]
    vulkan_offer: Option<(VulkanGpuId, std::path::PathBuf)>,
    #[cfg(target_os = "linux")]
    vulkan_disabled: bool,
    #[cfg(target_os = "linux")]
    vulkan_sets: std::collections::HashSet<u32>,
    #[cfg(target_os = "linux")]
    retired_vulkan: Option<VulkanSender>,
}

impl ChosenSender {
    /// Frames through a file until the editor offers others; `key` is that of the channel.
    pub(crate) fn new(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            surfaces: None,
            active: Active::File(FileFrameSender::default()),
            #[cfg(target_os = "linux")]
            vulkan_offer: None,
            #[cfg(target_os = "linux")]
            vulkan_disabled: false,
            #[cfg(target_os = "linux")]
            vulkan_sets: Default::default(),
            #[cfg(target_os = "linux")]
            retired_vulkan: None,
        }
    }

    /// Makes a set of IOSurfaces, when the editor offered them.
    #[cfg(target_os = "macos")]
    fn make_surfaces(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        set: u32,
    ) -> Option<FrameSet> {
        use super::surface_frames::SurfaceFrameSender;
        let (gpu, service) = self.surfaces.clone()?;
        if !matches!(self.active, Active::Surface(_)) {
            match SurfaceFrameSender::new(gpu, &service, &self.key) {
                Ok(sender) => self.active = Active::Surface(sender),
                Err(error) => return self.no_surfaces(&error),
            }
        }
        match self.active.sender().make(device, size, set) {
            Ok(frames) => Some(frames),
            Err(error) => self.no_surfaces(&error),
        }
    }

    /// Makes frames through a file from now on, after `error`.
    #[cfg(target_os = "macos")]
    fn no_surfaces(&mut self, error: &str) -> Option<FrameSet> {
        log::warn!("The frames go to the editor through a file: {error}");
        self.surfaces = None;
        None
    }
    #[cfg(target_os = "linux")]
    fn make_vulkan(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        set: u32,
    ) -> Option<FrameSet> {
        if self.vulkan_disabled {
            return None;
        }
        let Some((gpu, path)) = self.vulkan_offer.clone() else {
            self.disable_vulkan("the editor offered only frames through a file");
            return None;
        };
        if !matches!(self.active, Active::Vulkan(_)) {
            self.active = Active::Vulkan(VulkanSender::new(gpu, path, &self.key));
        }
        match self.active.sender().make(device, size, set) {
            Ok(frames) => {
                self.vulkan_sets.insert(set);
                Some(frames)
            }
            Err(error) => {
                self.disable_vulkan(&error);
                None
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn disable_vulkan(&mut self, reason: &str) {
        if !self.vulkan_disabled {
            log::warn!("The frames go to the editor through a file: {reason}");
            self.vulkan_disabled = true;
        }
    }

    #[cfg(target_os = "linux")]
    fn retire_vulkan(&mut self) {
        if matches!(self.active, Active::Vulkan(_)) {
            let before =
                std::mem::replace(&mut self.active, Active::File(FileFrameSender::default()));
            if let Active::Vulkan(mut sender) = before {
                sender.retire();
                self.retired_vulkan = Some(sender);
            }
        }
    }
}

impl FrameSender for ChosenSender {
    fn make(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        set: u32,
    ) -> Result<FrameSet, String> {
        #[cfg(target_os = "macos")]
        if let Some(frames) = self.make_surfaces(device, size, set) {
            return Ok(frames);
        }
        #[cfg(target_os = "linux")]
        {
            if let Some(frames) = self.make_vulkan(device, size, set) {
                return Ok(frames);
            }
            self.retire_vulkan();
        }
        if !matches!(self.active, Active::File(_)) {
            self.active = Active::File(FileFrameSender::default());
        }
        self.active.sender().make(device, size, set)
    }

    fn target(&self, slot: u32) -> Option<wgpu::Texture> {
        self.active.sender_ref().target(slot)
    }

    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String> {
        self.active.sender().prepare(device, queue, slot)
    }

    fn taken(&mut self, set: u32, slot: u32) {
        #[cfg(target_os = "linux")]
        {
            if let Active::Vulkan(sender) = &mut self.active {
                sender.returned(set, slot);
            }
            if let Some(sender) = &mut self.retired_vulkan {
                sender.returned(set, slot);
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (set, slot);
    }

    fn failed(&mut self, error: &str) -> bool {
        #[cfg(target_os = "linux")]
        if matches!(self.active, Active::Vulkan(_)) {
            self.disable_vulkan(error);
            return true;
        }
        let _ = error;
        false
    }

    fn refused_vulkan(&mut self, set: u32) -> bool {
        #[cfg(target_os = "linux")]
        if self.vulkan_sets.contains(&set) {
            self.disable_vulkan("the editor refused a Vulkan set");
            return true;
        }
        let _ = set;
        false
    }

    fn submit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String> {
        self.active.sender().submit(device, queue, slot)
    }

    fn finished(&mut self, device: &wgpu::Device, wait: Duration) -> Result<Vec<u32>, String> {
        #[cfg(target_os = "linux")]
        if let Some(sender) = &mut self.retired_vulkan {
            sender.reap(device)?;
        }
        self.active.sender().finished(device, wait)
    }

    fn offered(&mut self, kinds: &[StoreKind]) {
        self.surfaces = kinds.iter().find_map(|kind| match kind {
            StoreKind::Surface { gpu, service } => Some((*gpu, service.clone())),
            _ => None,
        });
        #[cfg(target_os = "linux")]
        if !self.vulkan_disabled {
            self.vulkan_offer = kinds.iter().find_map(|kind| match kind {
                StoreKind::Vulkan { gpu, socket } => Some((*gpu, socket.clone())),
                _ => None,
            });
        }
    }

    fn refused(&mut self) {
        if self.surfaces.take().is_some() {
            log::warn!("The editor cannot open the IOSurfaces: the frames go through a file");
        }
    }
}
