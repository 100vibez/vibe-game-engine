//! Frames as IOSurfaces on macOS (ADR-0076, step 3; ADR-0137): the game draws each frame into
//! a texture over an IOSurface, and the editor shows the same memory as a texture of its own
//! device. Nothing is copied or read back.
//!
//! The game makes a ring of [`SLOTS`] surfaces for each size, wraps each as a texture of its
//! device, and sends the editor a send right of a Mach port for each, in one message of Mach
//! to the service that the editor registered with the bootstrap server and named in
//! [`StoreKind::Surface`](super::StoreKind::Surface). The editor opens the surfaces of the
//! ports and wraps them as textures of its device.
//!
//! The game says that a frame is ready only once its GPU has finished the frame. The editor
//! reads the frame that it shows in place until it shows the next and its GPU has finished
//! the frames that read it; it says [`ToGame::Shown`](super::ToGame::Shown) when it shows a
//! frame and [`ToGame::Taken`](super::ToGame::Taken) when it no longer reads it. So the game
//! never draws into a surface that the editor may still read.

mod mach;
mod metal;
mod surface;

use std::sync::{mpsc, Mutex};
use std::time::Duration;

use super::frames::{FrameReceiver, FrameSender};
use super::{FrameSet, FrameStore};
use mach::{Mailbox, Service};
use metal::Use;
use surface::Surface;

use mach::service_name;
pub(super) use metal::registry_id;

/// How many surfaces a set has: up to three frames that the editor has not shown, as with
/// frames through a file (ADR-0103, "The pacing"), the one that the editor shows, and the one
/// that it showed before, which its GPU may still read.
pub(super) const SLOTS: usize = 5;

/// How long the editor waits for the surfaces of a set: the game sends them before it names
/// the set on the channel, so they are there unless something went wrong.
const RECEIVE_TIME: Duration = Duration::from_millis(500);

/// The editor's service that receives the surfaces.
pub(super) struct SurfaceService(Service);

impl SurfaceService {
    /// Registers the service of the channel whose key is `key`.
    pub(super) fn check_in(key: &str) -> Result<Self, String> {
        Service::check_in(&service_name(key)).map(Self)
    }

    /// The name of the service, for the game.
    pub(super) fn name(&self) -> &str {
        self.0.name()
    }

    /// Opens the surfaces of `frames`, which the game sent with `key`.
    pub(super) fn open(
        &self,
        frames: &FrameSet,
        key: &str,
    ) -> Result<SurfaceFrameReceiver, String> {
        let surfaces = self.0.receive(frames.set, key, RECEIVE_TIME)?;
        let size = (frames.width, frames.height);
        if surfaces.len() != frames.slots as usize || surfaces.iter().any(|s| s.size() != size) {
            return Err("the IOSurfaces are not those of the set".to_owned());
        }
        Ok(SurfaceFrameReceiver::new(frames.clone(), surfaces))
    }
}

/// The game's end of frames as IOSurfaces.
pub(crate) struct SurfaceFrameSender {
    /// The registry id of the editor's GPU.
    gpu: u64,
    /// The key of the channel, which the message of the surfaces carries.
    key: String,
    mailbox: Mailbox,
    current: Option<Current>,
}

/// The surfaces of one size.
struct Current {
    textures: Vec<wgpu::Texture>,
    /// The slots whose frames the GPU draws, with a submission after each, oldest first.
    pending: Vec<(u32, wgpu::SubmissionIndex)>,
    /// Where the GPU's callbacks say that a frame is drawn.
    drawn: mpsc::Sender<u32>,
    finished: Mutex<mpsc::Receiver<u32>>,
}

impl SurfaceFrameSender {
    /// Sends surfaces for the editor's GPU `gpu` to its service `service`, with `key`.
    pub(crate) fn new(gpu: u64, service: &str, key: &str) -> Result<Self, String> {
        Ok(Self {
            gpu,
            key: key.to_owned(),
            mailbox: Mailbox::look_up(service)?,
            current: None,
        })
    }
}

impl FrameSender for SurfaceFrameSender {
    fn make(
        &mut self,
        device: &wgpu::Device,
        (width, height): (u32, u32),
        set: u32,
    ) -> Result<FrameSet, String> {
        self.current = None;
        match registry_id(device) {
            Some(gpu) if gpu == self.gpu => {}
            Some(_) => return Err("the game draws on another GPU than the editor".to_owned()),
            None => return Err("the game does not draw with Metal".to_owned()),
        }
        let surfaces = (0..SLOTS)
            .map(|_| Surface::new(width, height))
            .collect::<Result<Vec<_>, _>>()?;
        let textures = surfaces
            .iter()
            .map(|surface| metal::texture(device, surface, Use::Draw))
            .collect::<Result<Vec<_>, _>>()?;
        self.mailbox.send(set, &self.key, &surfaces)?;
        let (drawn, finished) = mpsc::channel();
        self.current = Some(Current {
            textures,
            pending: Vec::new(),
            drawn,
            finished: Mutex::new(finished),
        });
        Ok(FrameSet {
            set,
            width,
            height,
            slots: SLOTS as u32,
            store: FrameStore::Surface { gpu: self.gpu },
        })
    }

    fn target(&self, slot: u32) -> Option<wgpu::Texture> {
        let current = self.current.as_ref()?;
        current.textures.get(slot as usize).cloned()
    }

    fn submit(&mut self, _: &wgpu::Device, queue: &wgpu::Queue, slot: u32) -> Result<(), String> {
        let current = self.current.as_mut().ok_or("no frames were made")?;
        // The frame's work is submitted: an empty submission after it is one to wait for.
        let submission = queue.submit(std::iter::empty());
        let submission = submission.ok_or("the frame was not submitted")?;
        let drawn = current.drawn.clone();
        queue.on_submitted_work_done(move || {
            // Nobody waits for frames of a set that is gone.
            let _ = drawn.send(slot);
        });
        current.pending.push((slot, submission));
        Ok(())
    }

    fn finished(&mut self, device: &wgpu::Device, wait: Duration) -> Result<Vec<u32>, String> {
        let Some(current) = self.current.as_mut().filter(|c| !c.pending.is_empty()) else {
            return Ok(Vec::new());
        };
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
        let finished = current
            .finished
            .get_mut()
            .map_err(|_| "the frames are broken")?;
        let drawn: Vec<u32> = finished.try_iter().collect();
        current.pending.retain(|(slot, _)| !drawn.contains(slot));
        Ok(drawn)
    }
}

/// The editor's end of frames as IOSurfaces: shows each frame in place.
pub(super) struct SurfaceFrameReceiver {
    frames: FrameSet,
    surfaces: Vec<Surface>,
    /// The texture of each slot on the editor's device, made when it is first shown.
    textures: Vec<Option<wgpu::Texture>>,
    /// The slot of the frame shown last, which the editor reads until it shows another.
    shown: Option<u32>,
    /// The slots shown before, until the GPU has finished the frames that read them.
    fading: Vec<u32>,
    /// Where the GPU's callbacks say that the editor no longer reads a slot.
    read: mpsc::Sender<u32>,
    unread: mpsc::Receiver<u32>,
}

impl SurfaceFrameReceiver {
    fn new(frames: FrameSet, surfaces: Vec<Surface>) -> Self {
        let (read, unread) = mpsc::channel();
        Self {
            textures: surfaces.iter().map(|_| None).collect(),
            frames,
            surfaces,
            shown: None,
            fading: Vec::new(),
            read,
            unread,
        }
    }

    /// The texture of `slot` on `device`, made the first time.
    fn texture(&mut self, device: &wgpu::Device, slot: u32) -> Result<wgpu::Texture, String> {
        let index = slot as usize;
        let surface = self.surfaces.get(index).ok_or("no such slot")?;
        if let Some(texture) = &self.textures[index] {
            return Ok(texture.clone());
        }
        if let FrameStore::Surface { gpu } = self.frames.store {
            if registry_id(device) != Some(gpu) {
                return Err("the editor shows the game on another GPU".to_owned());
            }
        }
        let texture = metal::texture(device, surface, Use::Show)?;
        self.textures[index] = Some(texture.clone());
        Ok(texture)
    }
}

impl FrameReceiver for SurfaceFrameReceiver {
    fn set(&self) -> &FrameSet {
        &self.frames
    }

    fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<wgpu::Texture, String> {
        let texture = self.texture(device, slot)?;
        if let Some(before) = self.shown.replace(slot).filter(|before| *before != slot) {
            // Every frame of the editor that read it is submitted: this one shows `slot`.
            let read = self.read.clone();
            queue.on_submitted_work_done(move || {
                let _ = read.send(before);
            });
            self.fading.push(before);
        }
        Ok(texture)
    }

    fn returned(&mut self) -> Vec<u32> {
        let unread: Vec<u32> = self.unread.try_iter().collect();
        self.fading.retain(|slot| !unread.contains(slot));
        unread
    }

    fn close(&mut self) -> Vec<u32> {
        // The game made new surfaces and does not draw into these again; the editor keeps
        // them while its GPU reads them.
        self.fading.drain(..).chain(self.shown.take()).collect()
    }
}
