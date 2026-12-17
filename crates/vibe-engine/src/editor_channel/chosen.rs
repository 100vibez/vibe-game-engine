//! The game's choice of how its frames go to the editor (ADR-0137): as IOSurfaces when the
//! editor offers them and the game can make them on the editor's GPU, and through a file
//! otherwise, and from the time the editor could not open them.

use std::time::Duration;

use super::frames::FrameSender;
use super::{FileFrameSender, FrameSet, StoreKind};

/// The sender of the frames that the game uses now.
enum Active {
    File(FileFrameSender),
    #[cfg(target_os = "macos")]
    Surface(super::surface_frames::SurfaceFrameSender),
}

impl Active {
    fn sender(&mut self) -> &mut dyn FrameSender {
        match self {
            Self::File(file) => file,
            #[cfg(target_os = "macos")]
            Self::Surface(surface) => surface,
        }
    }

    fn sender_ref(&self) -> &dyn FrameSender {
        match self {
            Self::File(file) => file,
            #[cfg(target_os = "macos")]
            Self::Surface(surface) => surface,
        }
    }
}

/// Makes each set of frames with the best sender that the editor accepts.
pub(crate) struct ChosenSender {
    /// The key of the channel, which the messages of IOSurfaces carry.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    key: String,
    /// The editor's GPU and service for IOSurfaces, when it offered them and they were not
    /// refused.
    surfaces: Option<(u64, String)>,
    active: Active,
}

impl ChosenSender {
    /// Frames through a file until the editor offers others; `key` is that of the channel.
    pub(crate) fn new(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            surfaces: None,
            active: Active::File(FileFrameSender::default()),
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
        if !matches!(self.active, Active::File(_)) {
            self.active = Active::File(FileFrameSender::default());
        }
        self.active.sender().make(device, size, set)
    }

    fn target(&self, slot: u32) -> Option<wgpu::Texture> {
        self.active.sender_ref().target(slot)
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
        self.active.sender().finished(device, wait)
    }

    fn offered(&mut self, kinds: &[StoreKind]) {
        self.surfaces = kinds.iter().find_map(|kind| match kind {
            StoreKind::Surface { gpu, service } => Some((*gpu, service.clone())),
            StoreKind::File => None,
        });
    }

    fn refused(&mut self) {
        if self.surfaces.take().is_some() {
            log::warn!("The editor cannot open the IOSurfaces: the frames go through a file");
        }
    }
}
