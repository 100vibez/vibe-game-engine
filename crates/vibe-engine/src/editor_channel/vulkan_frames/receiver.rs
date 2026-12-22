//! The editor imports the images when their first completed frame arrives, and returns a
//! sampled slot only after its release has completed on the editor's GPU.

use std::os::fd::OwnedFd;
use std::sync::mpsc;

use super::super::frames::FrameReceiver;
use super::super::{FrameSet, FrameStore};
use super::{image, ownership, socket, SLOTS};

pub(in crate::editor_channel) struct VulkanReceiver {
    frames: FrameSet,
    slots: Vec<Slot>,
    gpu: Option<(wgpu::Device, wgpu::Queue)>,
    shown: Option<u32>,
    candidate: Option<u32>,
    fading: Vec<u32>,
    released: mpsc::Sender<u32>,
    returned: mpsc::Receiver<u32>,
    retired: bool,
}

struct Slot {
    allocation: socket::Allocation,
    fd: Option<OwnedFd>,
    texture: Option<wgpu::Texture>,
}

impl VulkanReceiver {
    pub(in crate::editor_channel) fn open(
        frames: &FrameSet,
        transfer: socket::Transfer,
    ) -> Result<Self, String> {
        if frames.slots as usize != SLOTS
            || transfer.record.width != frames.width
            || transfer.record.height != frames.height
            || frames.width == 0
            || frames.height == 0
        {
            return Err("the Vulkan descriptors are not those of the set".into());
        }
        let slots = transfer
            .record
            .allocations
            .into_iter()
            .zip(transfer.fds)
            .map(|(allocation, fd)| Slot {
                allocation,
                fd: Some(fd),
                texture: None,
            })
            .collect();
        let (released, returned) = mpsc::channel();
        Ok(Self {
            frames: frames.clone(),
            slots,
            gpu: None,
            shown: None,
            candidate: None,
            fading: Vec::new(),
            released,
            returned,
            retired: false,
        })
    }

    fn texture(&mut self, device: &wgpu::Device, slot: u32) -> Result<wgpu::Texture, String> {
        let slot = self.slots.get_mut(slot as usize).ok_or("no Vulkan slot")?;
        if let Some(texture) = &slot.texture {
            return Ok(texture.clone());
        }
        let FrameStore::Vulkan { gpu } = self.frames.store else {
            return Err("not a Vulkan set".into());
        };
        if image::gpu_id(device, false) != Some(gpu) {
            return Err("the editor's Vulkan device or driver changed".into());
        }
        let fd = slot.fd.take().ok_or("no Vulkan memory descriptor")?;
        let texture = image::import(
            device,
            (self.frames.width, self.frames.height),
            slot.allocation,
            fd,
        )?;
        slot.texture = Some(texture.clone());
        Ok(texture)
    }

    fn release(&mut self, slot: u32) -> Result<(), String> {
        let (device, queue) = self.gpu.as_ref().ok_or("no editor GPU")?;
        let texture = self
            .slots
            .get(slot as usize)
            .and_then(|slot| slot.texture.as_ref())
            .ok_or("no imported texture")?;
        ownership::transfer(device, queue, texture, true)?;
        let released = self.released.clone();
        queue.on_submitted_work_done(move || {
            let _ = released.send(slot);
        });
        self.fading.push(slot);
        Ok(())
    }
}

impl FrameReceiver for VulkanReceiver {
    fn set(&self) -> &FrameSet {
        &self.frames
    }

    fn show(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<wgpu::Texture, String> {
        if self
            .gpu
            .as_ref()
            .is_some_and(|(previous, previous_queue)| previous != device || previous_queue != queue)
        {
            return Err("the editor's logical Vulkan device changed".into());
        }
        if self.retired || self.candidate.is_some() || self.fading.contains(&slot) {
            return Err("the editor still owns this Vulkan slot".into());
        }
        let texture = self.texture(device, slot)?;
        if self.shown == Some(slot) {
            return Ok(texture);
        }
        if self.gpu.is_none() {
            self.gpu = Some((device.clone(), queue.clone()));
        }
        ownership::transfer(device, queue, &texture, false)?;
        self.candidate = Some(slot);
        Ok(texture)
    }

    fn presented(&mut self, slot: u32) -> Result<(), String> {
        if self.candidate == Some(slot) {
            if let Some(before) = self.shown {
                self.release(before)?;
            }
            self.shown = self.candidate.take();
        }
        Ok(())
    }

    fn discard(&mut self) {
        if let Some(slot) = self.candidate.take() {
            if let Err(error) = self.release(slot) {
                log::warn!("Cannot release the Vulkan frame: {error}");
                self.candidate = Some(slot);
            }
        }
    }

    fn holds(&self, slot: u32) -> bool {
        self.shown == Some(slot) || self.candidate == Some(slot) || self.fading.contains(&slot)
    }

    fn returned(&mut self) -> Vec<u32> {
        if let Some((device, _)) = &self.gpu {
            let _ = device.poll(wgpu::PollType::Poll);
        }
        let slots: Vec<_> = self.returned.try_iter().collect();
        self.fading.retain(|slot| !slots.contains(slot));
        if self.retired {
            for &slot in &slots {
                self.slots[slot as usize].texture = None;
            }
        }
        slots
    }

    fn close(&mut self) -> Vec<u32> {
        self.retire();
        self.returned()
    }

    fn stop_accepting(&mut self) {
        self.retired = true;
        for index in 0..self.slots.len() {
            let held = self.holds(index as u32);
            let slot = &mut self.slots[index];
            slot.fd = None;
            if !held {
                slot.texture = None;
            }
        }
    }

    fn retire(&mut self) {
        // A displayed texture cannot be retired until the session knows that the next texture
        // has been shown.
        self.discard();
        self.stop_accepting();
        if let Some(slot) = self.shown.take() {
            if let Err(error) = self.release(slot) {
                log::warn!("Cannot release the Vulkan frame: {error}");
                // No Taken on failure. Keep the allocation until the channel closes.
                self.shown = Some(slot);
            }
        }
    }

    fn has_held(&self) -> bool {
        self.shown.is_some() || self.candidate.is_some() || !self.fading.is_empty()
    }
}
