//! Whether the shown light has arrived at the measured one, as the pass that moves it says.
//!
//! How long light is on its way depends on how bright it was, which only the GPU knows. After the
//! last measurement the pass says for a frame whether any pixel or any share of a probe is still
//! on its way. The answer is read a fixed number of frames later, so that the same scene rests in
//! the same frame each time.

use std::sync::{Arc, OnceLock};

use wgpu::{Buffer, CommandEncoder, Device};

use crate::work::CountedDevice;

/// Frames from a question to its answer. A window holds back fewer frames than that, so there the
/// answer is ready and nothing waits for it.
const FRAMES: u32 = 4;
const SIZE: u64 = 4;

enum Asked {
    Nothing,
    /// The copy is part of the frame before, which the GPU has by now.
    Copied,
    /// So many frames ago, and whether the answer can be read, once that is known.
    Mapped(u32, Arc<OnceLock<bool>>),
}

/// The question to the GPU, and its answer.
pub(super) struct Report {
    /// Not 0 when something is still on its way.
    pub flag: Buffer,
    answer: Buffer,
    asked: Asked,
}

impl Report {
    pub fn new(device: &Device) -> Self {
        let answer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Light On Its Way, Read"),
            size: SIZE,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            flag: super::storage(device, "Light On Its Way", 1, SIZE),
            answer,
            asked: Asked::Nothing,
        }
    }

    /// Forgets the question: the light goes somewhere else since it was asked.
    pub fn forget(&mut self) {
        if matches!(self.asked, Asked::Mapped(..)) {
            self.answer.unmap();
        }
        self.asked = Asked::Nothing;
    }

    /// Goes on by a frame. Returns whether everything had arrived in the frame that was asked
    /// about, once that is known.
    pub fn next_frame(&mut self, device: &Device) -> bool {
        let (frames, ready) = match &self.asked {
            Asked::Nothing => return false,
            Asked::Copied => (1, self.map()),
            Asked::Mapped(frames, ready) => (frames + 1, Arc::clone(ready)),
        };
        if frames >= FRAMES && ready.get().is_none() {
            // The GPU is far behind, as without a window. In a browser there is no waiting, and
            // the answer comes in a later frame.
            if let Err(error) = device.poll(wgpu::PollType::wait_indefinitely()) {
                log::warn!("The light of the probes is not known to have arrived: {error}");
            }
        }
        let known = ready.get().copied().filter(|_| frames >= FRAMES);
        let Some(can_be_read) = known else {
            self.asked = Asked::Mapped(frames, ready);
            return false;
        };
        // An answer that cannot be read is no reason to wait for it in each frame: it is asked
        // again.
        let arrived = can_be_read
            && (self.answer.slice(..).get_mapped_range())
                .is_ok_and(|bytes| bytes.iter().all(|byte| *byte == 0));
        self.forget();
        arrived
    }

    fn map(&self) -> Arc<OnceLock<bool>> {
        let ready = Arc::new(OnceLock::new());
        let done = Arc::clone(&ready);
        let read = move |result: Result<(), wgpu::BufferAsyncError>| {
            let _ = done.set(result.is_ok());
        };
        self.answer.slice(..).map_async(wgpu::MapMode::Read, read);
        ready
    }

    /// Asks about the pass that `mix` encodes, unless an answer is still to come.
    pub fn ask(&mut self, encoder: &mut CommandEncoder, mix: impl FnOnce(&mut CommandEncoder)) {
        let asks = matches!(self.asked, Asked::Nothing);
        if asks {
            encoder.clear_buffer(&self.flag, 0, None);
        }
        mix(encoder);
        if asks {
            encoder.copy_buffer_to_buffer(&self.flag, 0, &self.answer, 0, SIZE);
            self.asked = Asked::Copied;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question of `FRAMES` frames ago whose answer could or could not be read.
    fn answered(report: &mut Report, can_be_read: bool) {
        report.asked = Asked::Mapped(FRAMES, Arc::new(OnceLock::from(can_be_read)));
    }

    // Otherwise every frame would wait for the GPU from then on.
    #[test]
    fn an_answer_that_cannot_be_read_is_forgotten() {
        let Some(context) = crate::pass::test_context() else {
            return;
        };
        let mut report = Report::new(&context.device);
        answered(&mut report, false);
        assert!(!report.next_frame(&context.device));
        assert!(matches!(report.asked, Asked::Nothing));
    }
}
