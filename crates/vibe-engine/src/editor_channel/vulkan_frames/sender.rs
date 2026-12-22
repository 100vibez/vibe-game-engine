//! The game's Vulkan sets and their lifetime across resize and fallback.

use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use super::super::frames::FrameSender;
use super::super::{FrameSet, FrameStore, VulkanGpuId};
use super::{image, ownership, socket, SLOTS};

pub(crate) struct VulkanSender {
    gpu: VulkanGpuId,
    path: PathBuf,
    key: String,
    current: Option<Set>,
    retired: Vec<Set>,
}

struct Set {
    number: u32,
    textures: Vec<wgpu::Texture>,
    /// A slot needs an external acquire only after it has been released at least once.
    released: [bool; SLOTS],
    /// Work submitted even if it will never be announced after a resize.
    pending: Vec<(u32, wgpu::SubmissionIndex)>,
    handed: Vec<u32>,
    drawn: mpsc::Sender<u32>,
    finished: Mutex<mpsc::Receiver<u32>>,
}

impl Set {
    fn new(number: u32, textures: Vec<wgpu::Texture>) -> Self {
        let (drawn, finished) = mpsc::channel();
        Self {
            number,
            textures,
            released: [false; SLOTS],
            pending: Vec::new(),
            handed: Vec::new(),
            drawn,
            finished: Mutex::new(finished),
        }
    }

    fn take_finished(&mut self, announce: bool) -> Vec<u32> {
        let drawn: Vec<_> = self
            .finished
            .get_mut()
            .expect("only the game reads the completions")
            .try_iter()
            .collect();
        self.pending.retain(|(slot, _)| !drawn.contains(slot));
        if announce {
            self.handed.extend(&drawn);
        }
        drawn
    }

    fn in_use(&self) -> bool {
        !self.pending.is_empty() || !self.handed.is_empty()
    }
}

impl VulkanSender {
    pub(crate) fn new(gpu: VulkanGpuId, path: PathBuf, key: &str) -> Self {
        Self {
            gpu,
            path,
            key: key.to_owned(),
            current: None,
            retired: Vec::new(),
        }
    }

    pub(crate) fn retire(&mut self) {
        if let Some(set) = self.current.take().filter(Set::in_use) {
            self.retired.push(set);
        }
    }

    pub(crate) fn returned(&mut self, set: u32, slot: u32) {
        for frames in self.current.iter_mut().chain(&mut self.retired) {
            if frames.number == set {
                frames.handed.retain(|held| *held != slot);
            }
        }
        self.retired.retain(Set::in_use);
    }

    /// Completion of discarded work is just as important as completion of announced frames.
    pub(crate) fn reap(&mut self, device: &wgpu::Device) -> Result<(), String> {
        if self.retired.is_empty() {
            return Ok(());
        }
        device
            .poll(wgpu::PollType::Poll)
            .map_err(|error| error.to_string())?;
        for set in &mut self.retired {
            set.take_finished(false);
        }
        self.retired.retain(Set::in_use);
        Ok(())
    }

    fn export_set(
        &self,
        device: &wgpu::Device,
        size: (u32, u32),
        set: u32,
    ) -> Result<Vec<wgpu::Texture>, String> {
        if image::gpu_id(device, true) != Some(self.gpu) {
            return Err(
                "the game cannot export Vulkan memory on the editor's device and driver".into(),
            );
        }
        let mut textures = Vec::new();
        let mut allocations = Vec::new();
        let mut fds = Vec::new();
        for _ in 0..SLOTS {
            let (texture, allocation, fd) = image::export(device, size)?;
            textures.push(texture);
            allocations.push(allocation);
            fds.push(fd);
        }
        let record = socket::Record {
            key: self.key.clone(),
            set,
            width: size.0,
            height: size.1,
            allocations: allocations
                .try_into()
                .map_err(|_| "wrong number of allocations")?,
        };
        socket::send(&self.path, &record, &fds)
            .map_err(|error| format!("cannot send Vulkan frame descriptors: {error}"))?;
        Ok(textures)
    }
}

impl FrameSender for VulkanSender {
    fn make(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        set: u32,
    ) -> Result<FrameSet, String> {
        self.retire();
        let textures = self.export_set(device, size, set)?;
        self.current = Some(Set::new(set, textures));
        Ok(FrameSet {
            set,
            width: size.0,
            height: size.1,
            slots: SLOTS as u32,
            store: FrameStore::Vulkan { gpu: self.gpu },
        })
    }

    fn target(&self, slot: u32) -> Option<wgpu::Texture> {
        self.current.as_ref()?.textures.get(slot as usize).cloned()
    }

    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String> {
        let current = self.current.as_mut().ok_or("no Vulkan set")?;
        let index = slot as usize;
        let texture = current.textures.get(index).ok_or("no Vulkan slot")?;
        if current.released[index] {
            ownership::transfer(device, queue, texture, false)?;
            current.released[index] = false;
        }
        Ok(())
    }

    fn submit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: u32,
    ) -> Result<(), String> {
        let current = self.current.as_mut().ok_or("no Vulkan set")?;
        let texture = current
            .textures
            .get(slot as usize)
            .ok_or("no Vulkan slot")?;
        let submission = ownership::transfer(device, queue, texture, true)?;
        current.released[slot as usize] = true;
        let drawn = current.drawn.clone();
        queue.on_submitted_work_done(move || {
            let _ = drawn.send(slot);
        });
        current.pending.push((slot, submission));
        Ok(())
    }

    fn finished(&mut self, device: &wgpu::Device, wait: Duration) -> Result<Vec<u32>, String> {
        self.reap(device)?;
        let Some(current) = &mut self.current else {
            return Ok(Vec::new());
        };
        let Some((_, oldest)) = current.pending.first() else {
            return Ok(Vec::new());
        };
        let poll = if wait.is_zero() {
            wgpu::PollType::Poll
        } else {
            wgpu::PollType::Wait {
                submission_index: Some(oldest.clone()),
                timeout: Some(wait),
            }
        };
        match device.poll(poll) {
            Ok(_) | Err(wgpu::PollError::Timeout) => Ok(current.take_finished(true)),
            Err(error) => Err(error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests;
